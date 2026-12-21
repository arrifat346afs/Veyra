"""Host-independent tests for the Linux memory benchmark and child cleanup."""
import argparse
import importlib.util
import os
from pathlib import Path
import subprocess
import unittest
from unittest.mock import Mock, patch

spec = importlib.util.spec_from_file_location(
    "measure_idle_memory", Path(__file__).parents[1] / "measure-idle-memory.py")
benchmark = importlib.util.module_from_spec(spec)
spec.loader.exec_module(benchmark)


class MemoryBenchmarkTests(unittest.TestCase):
    def test_reads_only_expected_resident_counters_in_kib(self):
        contents = "0000-ffff ---p 00000000 00:00 0 [rollup]\n"
        contents += "".join(f"{field}: 42 kB\n" for field in benchmark.FIELDS)
        contents += "Referenced: 99 kB\n"
        with patch.object(Path, "read_text", return_value=contents):
            self.assertEqual(benchmark.read_memory(123), dict.fromkeys(benchmark.FIELDS, 42))

    def test_missing_counters_are_not_silently_zeroed(self):
        with patch.object(Path, "read_text", return_value="Rss: 42 kB\n"):
            with self.assertRaises(RuntimeError):
                benchmark.read_memory(123)

    def test_sample_counts_and_delays_must_be_positive(self):
        self.assertEqual(benchmark.positive_int("5"), 5)
        for value in ("0", "-1"):
            with self.assertRaises(argparse.ArgumentTypeError):
                benchmark.positive_int(value)

    def run_measurement(self, process, read_memory):
        args = argparse.Namespace(binary=Path("/bin/false"), folder=None,
                                  settle=1, samples=3, interval=1)
        with patch.object(subprocess, "Popen", return_value=process) as popen, \
             patch.object(benchmark, "read_memory", side_effect=read_memory), \
             patch.object(benchmark.time, "sleep"), \
             patch.dict(os.environ, {"WGPU_BACKEND": "vulkan"}):
            try:
                result = benchmark.measure(args)
            finally:
                self.environment = popen.call_args.kwargs["env"]
        return result

    def test_reports_median_range_and_isolates_then_removes_xdg_paths(self):
        process = Mock(pid=os.getpid())
        process.poll.return_value = None
        samples = [dict.fromkeys(benchmark.FIELDS, value) for value in (10, 40, 20)]
        result = self.run_measurement(process, samples)
        self.assertEqual(result["median_kib"]["Pss"], 20)
        self.assertEqual(result["range_kib"]["Rss"], [10, 40])
        self.assertEqual(result["backend_override"], "vulkan")
        for key in ("XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_DATA_HOME", "XDG_STATE_HOME"):
            self.assertFalse(Path(self.environment[key]).parent.exists())
            self.assertNotEqual(self.environment[key], os.environ.get(key))
        process.terminate.assert_called_once()
        process.wait.assert_called_once_with(timeout=5)

    def test_sampler_failure_still_terminates_child_and_removes_temporary_files(self):
        process = Mock(pid=os.getpid())
        process.poll.return_value = None
        with self.assertRaisesRegex(OSError, "unavailable"):
            self.run_measurement(process, OSError("unavailable"))
        process.terminate.assert_called_once()
        self.assertFalse(Path(self.environment["XDG_CONFIG_HOME"]).parent.exists())

    def test_unresponsive_child_is_killed_and_reaped(self):
        process = Mock(pid=os.getpid())
        process.poll.return_value = None
        process.wait.side_effect = [subprocess.TimeoutExpired("veyra", 5), 0]
        self.run_measurement(process, [dict.fromkeys(benchmark.FIELDS, 10)] * 3)
        process.kill.assert_called_once()
        self.assertEqual(process.wait.call_count, 2)

    def test_early_exit_is_not_reported_as_a_successful_measurement(self):
        process = Mock(pid=123)
        process.poll.return_value = 1
        with self.assertRaisesRegex(RuntimeError, "exited before sampling"):
            self.run_measurement(process, [])
        process.terminate.assert_not_called()
        process.wait.assert_called_once()


if __name__ == "__main__":
    unittest.main()
