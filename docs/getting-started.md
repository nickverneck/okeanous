# Getting started

Use the [root commands](../README.md). The tested host has Arch Linux, NVIDIA Vulkan, Node, npm, Chromium, Python 3, OpenSSL and rustup. Cargo needs the pinned XR git dependencies on first resolution. The core has no window or GPU requirements. For a build without local sibling dependencies, Cargo resolves Bevy and the pinned XR forks directly from the lockfile.

| Task | Command |
|---|---|
| Native Ocean Lab | `./dev native` |
| Core tests, including optional integrations | `cargo test -p okeanous --all-features` |
| Workspace and docs | `./dev validate` |
| WASM headless FFT library | `cargo build --locked --release --target wasm32-unknown-unknown -p okeanous --features spectrum` |
| WebGL2 application | `./dev web` |
| Browser and immersive tests with local server running | `HEADED=1 ./dev smoke && HEADED=1 ./dev xr` |
| WGSL parity, Chromium WebGPU on desktop | `HEADED=1 ./dev parity` |
| CPU, native, emulated XR | `./dev cpu`, `./dev bench-native`, `HEADED=1 ./dev benchmark` |
| Dataset | `./dev csv > waves.csv` |
| OpenFOAM discovery and mesh dictionary | `./dev foam > blockMeshDict` |
| Browser Lab controls, charts and replay | `HEADED=1 ./dev lab-test` |
| GPU FFT full-grid comparison | `./dev gpu` |
| Standing mode, buoy comparisons | `./dev tank`, `./dev buoy` |
| Recompute CFD | [External solver instructions](openfoam.md) |

## Controls

Use **P** for the next analytical sea, **F** to switch solvers, **V** to cycle shading, normals and elevation, **R** to reset time, **Space** to pause, **N** to advance by 1/72 s while paused and **↑/↓** to double or halve speed. In FFT mode **H** changes primary significant height, **T** changes peak period, **D** rotates the primary direction, **S** increments its seed, **C** toggles swell. The window title reports selections. The FFT view defaults to 30 Hz during playback. A paused step evaluates the requested time exactly. Set speed to zero or pause for comparisons.

Use environment variables such as `OCEAN_CELLS=144 OCEAN_PRESET=2 ./dev native`. The browser takes lower-case query parameters without the prefix, for example [reduced load](http://127.0.0.1:8042/?cells=80&waves=4&scale=0.75). Use the page menus and controller select in XR. Desktop key controls are native. Open [Ocean Lab](http://127.0.0.1:8042/lab.html) to edit parameters. Apply restarts the scene. The saved JSON contains a replay URL paused at the last instrumented time. The CSV records 129 points from X = −32 to +32 m at Z = −5 m. Normals are Gerstner normals. The Airy column uses the same amplitudes without horizontal displacement. PSD bins are 0.01 Hz wide, displayed below 0.8 Hz. The linear energy estimate includes all modes. The reference panel always uses the archived cases.

| Name | Meaning |
|---|---|
| preset | 0 calm, 1 rolling, 2 rough. Amplitude multipliers 0.28, 0.80 and 1.22 |
| amplitude, waves | Analytical amplitude multiplier 0–1.25 and first 1–8 components |
| angle, depth, current | Rotation in degrees, depth 5–1000 m, eastward current −5 to 5 m/s |
| speed, view | Clock multiplier 0–8, shading 0, normal 1 or elevation 2 |
| quality, cells | Grid presets below, overridden by 32–512 cells |
| solver, fft, cascades | `fft` selects spectra, size rounded up to a power of two 32–512, 1 or 2 systems |
| seed, hs, period, wind | Primary seed, Hs 0.05–3 m, period 3–8 s. Setting wind 5–10 m/s replaces explicit Hs and period with the fully developed model |
| shape, chop | jonswap, tma or phillips. Horizontal spectral strength 0–1. Phillips uses wind speed (default 8 m/s) and ignores peak period |
| swell, hz | Swell angle in degrees, FFT update rate 1–120 Hz |
| time, paused | Starting seconds and 1 for pause |
| load | Extra moving markers, 0–1024 |
| scale | WebXR framebuffer scale, 0.25–1.5 |
| baseline | 1 removes the renderer including sky, retaining CPU marker sampling |

Quality presets minimal, vr, balanced, desktop, high and research select 80, 144, 208, 256, 384 and 512 cells per side. Browser and native FFT default to 144. Native analytical defaults to 256. These are rendering settings with no implied accuracy rating. Use `OCEAN_CAPTURE=/tmp/sea.png OCEAN_BENCH=1 ./dev native` for a screenshot and automatic exit.

## Headless batch work

```sh
./dev engine-test
./dev volume bench
./dev datasets target/research
python3 validation/plot_engine.py target/research/column.csv target/research/wake.csv target/research/fields.png
./dev gpu-volume
./dev naval-check
./dev tank-study target/mesh-study
```

The first command runs release workspace tests with all features. The next two exercise the CPU backend and write research data. Plotting requires NumPy and Matplotlib. The last three commands independently exercise a compute adapter, a sibling Naval SDK and OpenCFD v2512. Use fresh directories. For a single CSV, redirect `./dev volume csv` or `./dev wake`. The [engine guide](engine.md) explains units, query semantics and model limits.
