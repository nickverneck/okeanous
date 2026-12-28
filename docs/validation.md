# Validation record

Initial checks on 2026-12-21. Workspace tests passed with 18 checks including the doctest, and 20 with all features. Reproduce with `cargo test --workspace --locked`, `./dev validate` and `HEADED=1 ./dev parity`. The last command also needs the browser dependencies installed. Strict all-target, all-feature Clippy, formatting and local API documentation generation passed.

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

## Extended checks · 2026-12-21

- **Mesh registration.** Project displaced triangle centroids back into the analytical field. Use eight rolling modes at 0, 1.7 and 8.4 s, origins (0,0) and (2,0), with the first label within 8 m of the world origin. At 80, 144 and 256 cells p95 absolute vertical errors were 20.082, 7.171 and 2.424 mm respectively. Maxima were 41.574, 19.720 and 6.004 mm. This measures tessellation independently of f32 shader error. The test enforces refinement and a 40 mm p95 ceiling for this fixture.
- **Spectrum.** JONSWAP, TMA and Phillips preserve assigned variance and align the directional moment with the specified direction (dot product above 0.99). Check inverse displacement and normals by finite differences. The [measured spectrum](../validation/buoy/README.md) revealed a substantial single-peak shape mismatch. The observed-band API reproduces each bin’s energy by construction.
- **Subsurface.** Airy pressure and velocity checks include surface and bed boundaries. Pressure quadrature, tide and displaced volume tests exercise the interaction API.
- **Finite volume.** Over one long-wave period, normalized mean absolute errors for a 10 μm standing wave in 1 m depth fell from 0.08765 to 0.04543 to 0.02313 at 40, 80 and 160 cells. A wet/dry bore conserved volume to 10⁻¹⁰ m³. A resting lake over variable bathymetry remained below 10⁻¹¹ m/s. A periodic drag and displacement test balanced reaction and water momentum to 10⁻⁹ N·s. These are small-domain checks.
- **Refraction.** The plane beach test uses H = 1 m, T = 10 s, incidence 0.45 rad, bed slope 1/20 and breaker index 0.78. Predicted H = 1.2061 m at depth 4.2 m. Limiting began at 1.8 m. Tests check dispersion, alongshore wavenumber, power accounting and surface gradient. Breaking onset is a model prediction.
- **External benchmark.** [OpenFOAM results](openfoam.md) and [four-model series](../validation/tank/comparison.csv) cover one reflecting standing mode. The tank data are numerical. Independent laboratory gauges, repeated experimental trials and calibrated engineering uncertainty are outstanding.
- **Applications.** Executed the coastal and underwater demos. Chromium passed Lab CSV, exact paused replay, TMA, reference charts and clock control tests. The packaged release also passed desktop smoke and Lab tests. IWER passed the analytical path, two FFT tiles and a separate one-tile choppy configuration. The developer reported successful Steam Frame use of the earlier analytical version. Physical refresh measurements, Quest 3 and headset tests of the expanded version remain outstanding.

## Engine checks · 2026-12-28

Run `./dev engine-test` for all-feature release workspace tests. **29 passed** including two doctests. Strict workspace Clippy and rustdoc passed. The core compiled to wasm32-unknown-unknown with spectrum and coastal features. The GPU, adapter and OpenFOAM runs below require additional resources and were executed separately.

- The periodic reference includes opposing waves and an oblique mode under current. At aligned nodes the spectral fields match the Airy column within 10⁻¹¹ m/s for velocity and 10⁻⁷ Pa for pressure. Finite differences along uniform drift test the material acceleration. Boundary tests include air, zero surface pressure, zero vertical motion at the bed, 5000 m depth and stale time rejection.
- In the 4 m depth case, 4, 8 and 16 vertical intervals gave velocity RMS errors of 3.394, 0.757 and 0.191 mm/s over 80 points. At a fixed test point, halving the time interval from 0.16 to 0.08 to 0.04 s reduced midpoint velocity errors from 1.958 to 0.490 to 0.123 mm/s. These are interpolation errors relative to the direct sum.
- [GPU parity](../benchmarks/desktop/gpu-volume.txt) compared two cascades on 4096 points and counter-propagating waves on a second set of 131 points at 0, 0.625 and 13.625 s. All 12,681 classifications agreed. Maximum errors were 1.44 μm elevation, 6.47 × 10⁻⁷ normal-vector distance, 9.15 × 10⁻⁷ m/s velocity, 1.59 × 10⁻⁶ m/s² acceleration, 0.01755 Pa gauge and 0.00631 Pa wave pressure. Test thresholds allow for f32 phase, FFT, interpolation and depth subtraction errors over this fixture. They are not general error bounds.
- The two-mass fixture used 0.25 m cells in a 48 × 32 m periodic basin. At 3 s, both moving pressures were removed. Peak absolute surface displacement declined from 57.030 mm to 11.224 mm by 4.5 s. The final absolute volume error was 2.73 × 10⁻¹² m³ and total momentum error 1.55 × 10⁻¹² N·s. These check conservation and persistence. No measured wake calibration is implied.
- [Naval compatibility](naval-integration.md) ran for 150 rigid-body steps. [Three CFD runs](openfoam.md) compared pressure and velocity against the full standing-wave time history. A repeat of the entire study reproduced all four reduced CSV tables byte for byte on this machine. Horizontal velocity convergence remains unresolved.
- Two invocations of `./dev datasets` produced byte-identical manifests and CSVs with 50,568 column samples and 49,152 wake cells. [The plot](../validation/engine.png) shows the column at time zero with uniform current removed from the arrows, and the wake at two times. Its wake color scale saturates at ±30 mm. The datasets are deterministic synthetic fixtures, unsuitable as independent ground truth for the models that generated them.
