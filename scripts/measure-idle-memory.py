#!/usr/bin/env python3
"""Sample a Veyra chooser's idle Linux memory without changing user settings.

Run one binary at a time, with the same window size, desktop, and folder. This
exercises the browser renderer without update checks or portal installation.
"""
import argparse
import json
from pathlib import Path
import os
import statistics
import subprocess
import tempfile
import time


FIELDS = ("Rss", "Pss", "Pss_Anon", "Pss_File", "Pss_Shmem",
          "Private_Clean", "Private_Dirty", "Swap")


def read_memory(pid):
    """Return kernel counters in KiB, not virtual address-space reservations."""
    values = {}
    for line in Path(f"/proc/{pid}/smaps_rollup").read_text().splitlines():
        key, separator, value = line.partition(":")
        if separator and key in FIELDS:
            values[key] = int(value.split()[0])
    if not all(key in values for key in FIELDS):
        raise RuntimeError("The kernel did not expose the required smaps counters")
    return values


def positive_int(value):
    number = int(value)
    if number < 1:
        raise argparse.ArgumentTypeError("must be at least 1")
    return number


def measure(args):
    binary = args.binary.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="veyra-idle-memory-") as directory:
        root = Path(directory)
        folder = args.folder.resolve(strict=True) if args.folder else root / "empty"
        if args.folder is None:
            folder.mkdir()
        if not folder.is_dir():
            raise ValueError("--folder must name a directory")
        environment = os.environ.copy()
        for variable, child in (("XDG_CONFIG_HOME", "config"),
                                ("XDG_CACHE_HOME", "cache"),
                                ("XDG_DATA_HOME", "data"),
                                ("XDG_STATE_HOME", "state")):
            environment[variable] = str(root / child)
        request = dict(title="Veyra idle memory measurement", accept_label="Open",
                       multiple=False, directory=False, save=False,
                       current_folder=str(folder), current_name="", filters=[],
                       filter_index=0, choices=[], files=[])
        with (root / "request.json").open("w+") as source, (root / "output.log").open("w+") as log:
            json.dump(request, source)
            source.seek(0)
            process = subprocess.Popen([str(binary), "--picker-json"], stdin=source,
                                       stdout=log, stderr=subprocess.STDOUT, env=environment)
            try:
                time.sleep(args.settle)
                samples = []
                for index in range(args.samples):
                    if process.poll() is not None:
                        log.seek(0)
                        raise RuntimeError(f"Veyra exited before sampling:\n{log.read()}")
                    samples.append(read_memory(process.pid))
                    if index + 1 < args.samples:
                        time.sleep(args.interval)
                maps = Path(f"/proc/{process.pid}/maps").read_text()
                # Driver names are diagnostic evidence, not a GPU-memory total.
                mappings = sorted({line.split(None, 5)[5] for line in maps.splitlines()
                                   if len(line.split(None, 5)) == 6})
                return dict(binary=str(binary), folder=str(folder), samples=args.samples,
                            settle_seconds=args.settle, interval_seconds=args.interval,
                            backend_override=environment.get("WGPU_BACKEND"),
                            median_kib={key: statistics.median(s[key] for s in samples)
                                        for key in FIELDS},
                            range_kib={key: [min(s[key] for s in samples),
                                            max(s[key] for s in samples)] for key in FIELDS},
                            mapped_files=mappings)
            finally:
                if process.poll() is None:
                    process.terminate()
                try:
                    process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, help="Veyra binary to launch")
    parser.add_argument("--folder", type=Path, help="folder to browse (default: empty temporary folder)")
    parser.add_argument("--settle", type=positive_int, default=10, help="seconds before sampling (default: 10)")
    parser.add_argument("--samples", type=positive_int, default=5)
    parser.add_argument("--interval", type=positive_int, default=1, help="seconds between samples")
    args = parser.parse_args()
    try:
        print(json.dumps(measure(args), indent=2))
    except (OSError, RuntimeError, ValueError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
