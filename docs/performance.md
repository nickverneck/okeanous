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

## Expanded build · 2026-12-21

Same workstation. Native Bevy release, 300 frame intervals per run in milliseconds. The flume uses the default presentation mode. The other scenes request AutoNoVsync.

| Scene | Median | p95 | p99 |
|---|---:|---:|---:|
| Coastal flume | 16.654 | 18.203 | 18.547 |
| Underwater traverse | 3.530 | 4.464 | 5.339 |
| Choppy FFT with world inversion per vertex | 3.740 | 8.995 | 10.026 |
| Choppy FFT with cached labels and forward mapping | 3.522 | 5.151 | 5.568 |

Reproduce the last row with `OCEAN_BENCH=1 OCEAN_CHOP=0.4 OCEAN_CELLS=80 OCEAN_CASCADES=1 cargo run --release --example spectral_ocean`. These single runs suggest a benefit. The original timing predates commit 43d8817. Further samples are needed to characterize variability.

`./dev gpu` validates one compute band on the RTX 3080. [Host submit and wait times](../benchmarks/desktop/gpu.txt) had medians of 107–135 μs for 64² through 512². Every grid point at t = 13.625 s agreed with the f64 transform within 1.914 × 10⁻⁶ m (acceptance 3 × 10⁻⁵ m). This includes queue synchronization and excludes validation readback and rendering. Output, scratch and spectrum buffers occupy 28 N² bytes plus a 16-byte clock, excluding driver overhead. The GPU transform is independent of WebGL2.

The [one-minute IWER run](../benchmarks/desktop/load128/timings.json) with [128 additional markers](../benchmarks/desktop/load128/metrics.json) at 3456 × 1728 recorded 3,592 callback intervals, median 16.7 ms, p95 18.6 ms, p99 20.5 ms and maximum 155.6 ms including startup. The capture reported 12 WebGL draws. Average callback CPU time through capture was 4.24 ms. This desktop emulator run gives no physical headset frame budget. See [reproduction and headset procedure](xr-integration.md).

## Volumetric engine · 2026-12-28

Release builds on the same host. Two 64² cascades with 3142 bins, nine depth levels and current (0.35, −0.1) m/s. Each run uses 10 warm-ups and 100 timed iterations. All numbers below are microseconds per operation.

| Operation | Median | p95 | p99 |
|---|---:|---:|---:|
| CPU direct sum, one probe | 391.3 | 772.1 | 780.5 |
| CPU cached batch of 4096 | 1407.7 | 1427.4 | 1435.6 |
| CPU fresh column | 8209.2 | 8289.6 | 8310.3 |
| CPU rolling update | 4993.0 | 5027.8 | 5040.2 |
| GPU column and 4096 queries | 151.4 | 316.6 | 423.4 |

[CPU benchmark](../benchmarks/desktop/volume.txt) uses `./dev volume bench`. The steady-state stream reuses the prior endpoint, precomputed depth factors and work buffers. The cached batch excludes grid creation. [GPU benchmark](../benchmarks/desktop/gpu-volume.txt) uses `./dev gpu-volume` on an RTX 3080. It includes encoding, queue submission and waiting for the full device workload. Positions were already uploaded. The benchmark reads results back only for parity checks. The two paths have different precision and probe distributions. These are component measurements on one host, with no rendering or thermal budget implied.
