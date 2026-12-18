# Validation record

Executed on 2026-12-18. The workspace tests passed with nine checks including a doctest, and ten with all features including the OpenFOAM format test. Reproduce with `cargo test --workspace --locked`, `./dev validate` and `HEADED=1 ./dev parity`. The last command also needs the browser dependencies installed. Strict all-target, all-feature Clippy, formatting and local API documentation generation passed.

| Evidence | Tested range and pass criterion |
|---|---|
| Analytical limits | Deep and shallow phase and group speeds. Shallow limit within 10⁻⁸ m/s at k = 10⁻⁷ rad/m. Group speed vs central derivative at three k values within 10⁻⁹ relative |
| Travel | Sinusoid crests over five periods within 10⁻¹² m |
| Displacement | 500 crossing-wave labels in a current recover positions within 10⁻⁹ m. A further 2048 labels at kr = 0.949 agree within 3 × 10⁻⁹ m |
| Kinematics | Central differences at 10⁻⁵ steps agree with velocity, acceleration and tangent orthogonality within 10⁻⁸ in respective SI units |
| Pressure | Unit submerged cube top and bottom yield ρg upward. Air, below-bed and unsupported pressures are absent |
| FFT | 64² grid at 0, 17 and 1234 s. Hm0 within 10⁻¹² m of 1 m. Grid-point height within 10⁻¹¹ m of direct Fourier sum. Verified directional support, exact same-build replay, two-system superposition, time midpoint and rejection of stale queries |
| GPU comparison | Same WGSL displacement function on desktop NVIDIA WebGPU, 256 labels, 8 modes, nonzero drift, shifted origin and 12003.1 s. Maximum absolute component difference 1.431 × 10⁻⁶ across positions in metres and unit normals against CPU results rounded to f32. Acceptance below 10⁻⁵ |
| Formats | Tank mesh text and two scalar probe rows, invalid dimensions and invalid numeric input |

Tolerances reflect f64 rounding, cancellation in differencing, horizontal inverse conditioning and f32 phase/trigonometric error. They apply to the specified ranges. FFT normalization constrains Hm0 by construction. The check detects scaling and transform errors and supplies no independent sea-state calibration. The GPU comparison checks vertex math. Triangle interpolation, per-eye optics and WebGL shader translation are separate concerns.

## Application observations

- Executed analytical, floating, sampling and two-band spectral Bevy examples under Vulkan. Inspected images including [analytical](../benchmarks/desktop/gerstner.png), [spectral](../benchmarks/desktop/spectrum.png) and [stereo](../benchmarks/iwer/eyes.png). Rust examples in the README and integration guides compiled.
- Built WebGL2 WASM, independently built the headless spectral library for WASM, and passed Chromium desktop smoke and Quest 3 IWER tests. Assertions cover non-flat, differing, changing eye images, motion, 64 mm simulated eye separation, controllers, session interruption, exit and restart. The emulator provided symmetric projections. Asymmetric optical calibration remains open.
- Generated 32,768 CSV rows from eight frames of the seeded default band. Columns describe elapsed seconds, X/Z, absolute elevation and normal components. Regenerate using `./dev csv`. Record commit and configuration alongside exported data.
- Served the headset package over LAN TLS, checked the local certificate chain and compared the served WASM bytes with dist. No evidence from a physical device is implied.

There are no tank measurements, real buoy records, field trials, calibrated pressure measurements or engineering certification. No complete OpenFOAM case, coastal convergence test, physical Quest 3 or Steam Frame run was performed. Earlier headset observations of the independent SDK cannot validate this workload.
