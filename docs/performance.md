# Performance record

2026-12-18 on Arch Linux, Ryzen 7 2700X, RTX 3080, NVIDIA 620.85.02. Rust 1.100.1, Bevy 0.20.1, wgpu 30.0.2. Release uses opt-level s. Values are wall-clock milliseconds. Runs are short, single-host development measurements.

| Path | Median | p95 | p99 |
|---|---:|---:|---:|
| Vulkan baseline, deck and markers without sky or water | 3.168 | 3.953 | 4.850 |
| Vulkan analytical plus followers, 256 cells | 3.468 | 3.988 | 4.217 |
| Vulkan analytical alone with deck | 3.481 | 4.061 | 4.398 |
| Vulkan two 64² FFTs, 144 cells | 3.573 | 7.719 | 8.165 |
| Vulkan normal diagnostic | 3.504 | 4.069 | 4.320 |
| Chromium desktop WebGL2, 240 intervals | 16.6 | 17.4 | 66.7 |
| Chromium IWER, 960 × 540 | 16.7 | 18.3 | 19.7 |
| Chromium IWER, 3456 × 1728 | 16.7 | 17.9 | 21.0 |

Native uses Bevy Time<Real> after four seconds and 100 extra warm-up frames, then 300 frames. The window manager produced a 936 × 1051 capture despite the 1280 × 720 request. The measured difference of medians with and without water and sky is 0.30 ms. Scheduling and GPU overlap preclude interpreting this as isolated GPU time. See [native measurements](../benchmarks/desktop/native.csv). Use `OCEAN_BASELINE=1 ./dev bench-native` then `./dev bench-native`. For the FFT case use `OCEAN_SOLVER=fft ./dev bench-native`.

## CPU reference

`./dev cpu` uses 10 warm-ups and 100 timed batches or frames. Per-query percentiles describe batch averages. Median eight-mode inverse cost was 1.215 µs, about 823k queries/s. One bilinear snapshot query was 0.066 µs, about 15 million/s. A full single-band CPU frame took 0.078, 0.300 and 1.734 ms at 64², 128² and 256². [All percentiles](../benchmarks/desktop/cpu.txt). The lab uses 30 Hz sampled frames, with mesh reconstruction and upload. Investigate that cost before moving the FFT to compute. A 64² height tile alone is 32 KiB, excluding scratch, coefficients and plans. Process memory and headset allocation peaks have not been characterized.

## Browser evidence

Chromium 158.0.8127.107 in headed mode used ANGLE on NVIDIA. First run `./dev serve` after the web build. In another shell run the commands below.

```sh
export HEADED=1
./dev smoke
./dev xr
./dev benchmark
LARGE=1 ./dev benchmark
LARGE=1 XR_URL='http://localhost:8042/?baseline=1' ./dev benchmark
LARGE=1 XR_URL='http://localhost:8042/?cells=80&waves=4' ./dev benchmark
```

IWER intervals are XR callback timestamps summarized every 30 samples from a rolling window of up to 720. The test separately measures 240 warm frames over about 4 s, roughly 60 FPS. It then reads the eye buffers for validation. The interval series can include startup and test overhead. Desktop startup varied, with p99 of [17.7](../benchmarks/desktop/browser.json) and [66.7](../benchmarks/desktop/browser-second.json) ms. A first native debug capture was blank before shaders became available. Capture after warm-up.

- The [small stereo run](../benchmarks/iwer/metrics.json) had 111,431 unequal corresponding pixels and nine instrumented WebGL draws. The [session timing](../benchmarks/iwer/timings.json) had 4.57 ms average callback CPU time and 173 estimated missed intervals against the simulated 90 Hz rate. These are estimates, not compositor drop counts.
- At 3456 × 1728 the [full scene](../benchmarks/large/default.json) averaged 4.30 ms CPU versus [3.75 ms](../benchmarks/large/baseline.json) without water and sky. Nine versus five draws. The [lighter variant](../benchmarks/large/minimal.json) used 80 cells, four waves and no cosmetic ripple shading, averaging 4.77 ms. The tails and timer samples overlap. No consistent speedup is established.
- GPU polls record the latest asynchronous WebGL timer result every 30 frames where available. At large resolution the default polls ranged from 0.64 to 3.99 ms. Values may repeat and cover the whole render callback. The independent [first large run](../benchmarks/large/metrics.json) verifies actual framebuffer size. Region-specific GPU timings and hardware frame drops remain unmeasured.

72, 90 and 120 Hz allow 13.89, 11.11 and 8.33 ms per whole application frame. A provisional 72 Hz design goal is at most 1 ms CPU and 3 ms GPU incremental cost at p95 for water. This is an engineering target. Establish it on each headset by repeated warm A/B runs with the same scale and additional representative workload, then compare thermal performance. No sustainable hardware rate or gameplay margin is claimed.
