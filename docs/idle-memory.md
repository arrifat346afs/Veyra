# Idle memory investigation

## What idle memory includes

Veyra uses GPUI/wgpu, not GTK's renderer. A mostly empty window still needs a
GPU device, compiled graphics pipelines, frame/swapchain buffers, glyph and
icon atlases, font shaping data, and the desktop/GIO integration. File previews
add decoded images and GPU texture storage. Window size, display scaling, driver,
build profile, and the folder contents all affect the result.

Do not confuse these Linux measurements:

- **RSS** counts resident pages, including shared libraries in full.
- **PSS** apportions shared pages among their users; it changes when other apps
  start or stop using the same libraries.
- **Pss_Anon** helps distinguish live/private heap and allocator retention from
  file-backed code and fonts. It is not the complete application footprint.
- **Private_Clean + Private_Dirty** is unique resident memory (USS).
- **VIRT** includes address-space reservations, not just physical RAM.
- Discrete GPU VRAM is **not** completely accounted for by `smaps`; these numbers
  must not be presented as total CPU + GPU memory.

An idle figure around 160 MB by itself does not establish a leak. Compare the
same metric, window size and workload over time. A folder containing images can
legitimately use more than an empty one even after thumbnail work has stopped.

## Findings and change

The vendored GPUI renderer created a wgpu instance with **both Vulkan and
OpenGL enabled** before selecting an adapter. On the investigated NVIDIA
Wayland host, that initialized EGL/OpenGL and Mesa/LLVM libraries even though
Vulkan ultimately rendered the window. Those libraries and driver allocations
stayed resident while idle.

Native startup now first attempts **hardware Vulkan only**. If surface creation,
adapter selection, device creation or surface configuration fails, it retries
with the **original Vulkan + OpenGL selection**. Software rendering remains
available in the startup fallback; device-loss recovery still rejects software
renderers, as before. Subsequent windows share the selected context instead of
initializing another backend stack.

The standard `WGPU_BACKEND` override is now honored (`vulkan`, `gl`, or a
comma-separated list). An explicit override disables automatic backend retry,
which makes driver diagnosis reproducible. An unsupported override may prevent
a window from opening; unset it to restore automatic selection.

No thumbnail quality, theme icons, fonts, animation preferences, or transparency
settings were removed or reduced. `AllAssets` embeds the icon catalog but loads
icons on demand; removing it would break icons without addressing the measured
source of memory use. Thumbnail generation already uses a two-worker pool,
256-pixel native previews and a per-decoder allocation limit. Navigation already
releases departed previews in the single-window case.

## Measured release result

Host: x86_64 Linux 7.3.9, Hyprland/Wayland, NVIDIA 620.85.02, Rust 1.100.1.
Both columns use **the same optimized release binary**, a 1261 × 1383 chooser
window, default preferences, an empty folder, and fresh isolated XDG directories.
The control uses `WGPU_BACKEND=vulkan,gl` to reproduce the old eager backend
initialization; the changed default leaves `WGPU_BACKEND` unset. Each value is
the median of five samples after ten seconds idle.

| Metric | Eager Vulkan + GL control | Lazy/default | Reduction |
|---|---:|---:|---:|
| RSS | 347.0 MiB | 224.0 MiB | **123.0 MiB (35.5%)** |
| PSS | 299.1 MiB | 200.1 MiB | **99.0 MiB (33.1%)** |
| Anonymous PSS | 53.1 MiB | 43.6 MiB | 9.5 MiB |

A preceding release run gave 346.2 → 222.7 MiB RSS and 298.5 → 198.8 MiB PSS.
Neither run swapped. `/proc/PID/maps` confirms that the control loaded NVIDIA
EGL/OpenGL, Mesa Gallium and LLVM libraries, while the default did not. Separate
before/after debug binaries also showed approximately 120 MiB lower RSS.

These are **host-specific controlled chooser measurements**, not a promise that
a particular normal-browser session will reach a given absolute number. In
particular, the user's reported “160 MB” cannot be equated with this table
without knowing the process monitor's metric, window size, directory and
sharing state. The clearest finding is the avoidable second graphics-driver
stack, not that all of the reported memory was file data or a leak.

## Reproduce

Use two builds from the same compiler, Cargo lockfile and build profile. For
example, build the base revision in a separate worktree and this revision with
`cargo build --release --locked --jobs 2`. Do not compare a debug binary with an
optimized package. Close other Veyra test windows first, and keep the benchmark
window at the same size in both runs (especially on a tiling compositor).

```sh
python3 scripts/measure-idle-memory.py /path/to/base/veyra > before.json
python3 scripts/measure-idle-memory.py target/release/veyra > after.json

# A separate thumbnail workload; wait longer for large or uncached folders:
python3 scripts/measure-idle-memory.py target/release/veyra \
  --folder /path/to/images --settle 30 > images.json

# Driver diagnosis, only if the host supports this backend:
WGPU_BACKEND=gl python3 scripts/measure-idle-memory.py target/release/veyra
```

The Linux-only script opens the shared browser in chooser mode, isolates XDG
configuration/data/cache/state in a temporary directory, waits ten seconds,
and samples `/proc/PID/smaps_rollup` five times one second apart. It reports
medians/ranges in **KiB** and mapped library paths, then terminates only its own
child and removes its temporary directory. It neither installs a portal nor
runs update checks. Chooser measurements are a controlled renderer baseline,
not a claim about every normal-browser session. The image workload uses a fresh
Veyra thumbnail cache on each run; font and driver disk caches remain host-wide.
Do not interact with the benchmark window while measuring.

For an already running normal browser, inspect `cat /proc/PID/smaps_rollup`
and compare its mappings with `cat /proc/PID/maps`. Include the separate
`veyra --portal` process if your process monitor groups it with the browser.

## Verification and limitations

- Application regression suite: `cargo test --locked --jobs 2 --bin veyra`.
- Backend order, early success, fallback, diagnostic overrides, recovery policy,
  and aggregate errors: `cargo test --locked --jobs 2 -p gpui-pre-wgpu --test native_context`.
  This standalone target avoids unrelated upstream unit tests that require
  absent Zed font fixtures and headless-test dependencies in this vendor snapshot.
- Native Vulkan window smoke test on the development host.
- Forced GL/software startup is **not supported by the host's NVIDIA display
  stack with either the base or changed binary**. Successful real GL/software
  fallback and suspend/device-loss recovery need coverage on suitable hardware;
  policy unit tests are not a substitute for those hardware checks.
- Benchmark parser/isolation/cleanup tests: `python3 -m unittest discover -s scripts/tests -v`.
- Empty-folder and thirty generated 1920×1080 JPEG chooser workloads both open
  successfully before and after the change; no thumbnail settings were reduced.

## Further opportunities (not implemented here)

- The content layout constructs every file tile/row, rather than using a
  virtualized list/grid. Large-directory element state can therefore grow with
  the number of entries; virtualization needs careful selection, scrolling,
  variable-height filename and drag/drop regression testing.
- Preview cleanup deliberately avoids evicting globally shared assets with
  multiple windows. Window-aware ownership or a byte-budgeted decoded-image
  cache would help long multi-window browsing sessions. A fixed item count is
  not a reliable byte budget.
- Path antialiasing and popup blur retain render targets. Making target
  lifetimes match scene use could save GPU/shared graphics memory, but needs
  rendering and frame-time tests rather than blindly disabling visual features.
- JPEG decoder-side scaling could reduce thumbnail-generation peaks. The
  current native decoder decodes the source before resizing; its allocation
  limit is a per-worker limit, not a global memory budget. Do not paper over
  this by calling `malloc_trim` every frame or globally changing allocator
  behavior without a separate measured workload.

## Established implementations reviewed

- [Nautilus icon cache](https://github.com/GNOME/nautilus/blob/master/src/nautilus-icon-info.c):
  cache keys include size/scale; unused icons are reaped after an idle period.
  This informs future image-cache ownership work, but does not address an
  eagerly initialized graphics backend.
- [Nautilus thumbnails](https://github.com/GNOME/nautilus/blob/master/src/nautilus-thumbnails.c):
  queued/cancellable generation on a dedicated worker; Veyra already has a
  bounded worker pool and skips cancelled requests.
- [wgpu 30 backend selection](https://docs.rs/wgpu/30.0.1/wgpu/struct.Backends.html)
  and [instance configuration](https://docs.rs/wgpu/30.0.1/wgpu/struct.InstanceDescriptor.html):
  enable only the backend being attempted and use the standard `WGPU_BACKEND`
  diagnostic convention. Veyra retains its surface-tested adapter selection
  rather than assuming the first enumerated GPU can present to the compositor.
