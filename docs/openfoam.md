# External CFD integration

The tested target is OpenCFD interFoam v2512, using the pinned 2512.0-2 Linux amd64 Debian packages. I selected this release for reproducibility on this host. It has no established accuracy advantage over the [Foundation](https://openfoam.org/) distribution. See the [OpenCFD release history](https://www.openfoam.com/download/release-history).

```sh
# Optional local extraction on compatible Linux hosts with curl, ar and bsdtar
scripts/foam-runtime
./dev foam > target/blockMeshDict
./dev cfd target/run-coarse
./dev cfd target/run-fine fine
python3 validation/tank/check.py target/run-coarse target/run-fine
./dev tank target/run-fine/comparison.csv
```

The extraction verifies SHA-256 digests, writes under target/foam and changes no system configuration. The runner sources that local runtime when present. Otherwise initialize an appropriate shell externally. Discovery uses WM_PROJECT_VERSION and PATH. The separate [mesh dictionary](../validation/blockMeshDict) is a 40 m open-ended mesh example. Use fresh directories for the standing-wave cases.

## Executed case

`StandingWave::generate` initializes a reflecting tank of length 8 m with 1 m water, 0.5 m air and one empty transverse cell. The laminar water and air phases have densities 1025 and 1.2 kg/m³. Start from rest with η = 0.05 cos(πx/8) m. Generate each vertical volume fraction directly, then run blockMesh, checkMesh and interFoam. Use slip walls, an atmospheric top, maximum fluid/interface Courant numbers 0.4/0.3 and a time cap proportional to mesh spacing. The reference period from finite-depth dispersion is 5.236761 s.

Integrate alpha.water by column and project onto the first cosine mode. The ASCII reader assumes one uniform serial block with X fastest. The 41 output times include the initial field. [Probes](https://doc.openfoam.com/2306/tools/post-processing/function-objects/sampling/probes/) record U and reduced pressure p_rgh at (2, 0.5, −0.51) in OpenFOAM coordinates. Map vectors from Okeanous to (X,−Z,Y) and back on export. The submerged probe comparison uses the linear unsteady pressure term relative to the hydrostatic column at mean level. Reduced pressure is case-specific. Do not feed it directly into gauge-pressure force quadrature.

| Grid | Mode RMS vs Airy | Reduced pressure RMS | East velocity RMS | Up velocity RMS | Max volume error |
|---|---:|---:|---:|---:|---:|
| 80 × 30 | 0.247 mm | 4.147 Pa | 5.68 mm/s | 0.82 mm/s | 1.0022 × 10⁻⁶ m³ |
| 160 × 60 | 0.192 mm | 2.505 Pa | 5.98 mm/s | 0.24 mm/s | 1.0234 × 10⁻⁶ m³ |

Both meshes passed checkMesh and both runs reached End. Last pressure residuals were 8.235 × 10⁻⁹ and 9.707 × 10⁻⁹. [Errors](../validation/tank/errors.csv) include every gauge row. Horizontal velocity and volume errors increased slightly. Point sampling, nonlinear effects and simultaneous time and space refinement complicate interpretation. These are numerical comparisons over one period, insufficient for an order estimate or engineering certification.

`launch` captures logs and returns a foreground child. Use try_wait, kill and wait, and poll `Progress::parse` on its log. Only run trusted cases. MPI supervision and general mesh ingestion are outside this runner.

## Next tests

For driven waves verify names and dictionaries against matching tutorials before applying the [wave model guide](https://doc.openfoam.com/2312/tools/processing/models/wave/). The standing case has no inlet wave generator or absorber.

Separately test [Foundation 14](https://openfoam.org/release/14/) with foamRun and the incompressibleVoF module. The earlier [module reference](https://cpp.openfoam.org/v12/classFoam_1_1solvers_1_1incompressibleVoF.html) describes two immiscible isothermal phases, optional mesh motion and adaptation. Keep each distribution's dictionaries and runner separate.

1. Freeze the solver, tutorial provenance, mesh, gravity, phase properties, initial alpha.water, pressure reference, top boundary and time controls. Run blockMesh and checkMesh first.
2. Use a small regular wave, matched depth and Stokes I inlet. Establish still-water drift, three elevation gauges, reflection coefficient and volume balance. Refine mesh and timestep independently. Check interface and flow Courant numbers. Measure phase, height, velocity and reconstructed pressure against linear theory.
3. Verify absorption outside its shallow-water regime before relying on it. Add breaking waves, turbulence sensitivity, coastal bathymetry, dynamic meshes and generic moving boundaries only after baseline convergence. Validate against laboratory data before engineering use.
4. Store fields, time, dimensions, locations, mesh hash, solver version, residual histories and uncertainty alongside reduced-model datasets. Naval applications bring their own hull geometry.
5. Profile pressure solves, assembly, mesh updates, transfers and I/O. Compare the stock solver with PETSc4FOAM, NVIDIA AmgX, Ginkgo adapters and current GPU branches using equal residuals, conservation error and wall-clock accounting. See the [GPU project survey](https://wiki.openfoam.com/images/4/45/GpuFOAM.pdf). No acceleration layer is justified by current measurements.

## Licensing

Keep GPL programs external, exchange files, and retain upstream notices. No OpenFOAM program or case source is bundled. Distribution of GPL binaries or modifications requires checking the applicable license and corresponding-source obligations. Reassess combined distribution or linking before shipping. See [GPLv3 sections 5–6](https://www.gnu.org/licenses/gpl-3.0.html). The Rust wrapper is not a reimplementation of the solver.

## Grid and time sensitivity · 2026-12-28

Run `./dev tank-study target/mesh-study` with a fresh directory. This executes three complete serial cases, extracts pressure and velocity and compares the spectral solver at every gauge timestamp. Two 0.025 m travelling components with opposite wavevectors and equal initial crest phases reproduce the 0.05 m standing mode. The FFT uses 8² points on a 16 m period, 17 evenly spaced vertical levels and a probe on an XZ grid knot. The direct solver evaluates the same modes at the stretched probe depth. The [earlier comparison](../validation/tank/errors.csv) uses unstretched Airy theory.

| Case | Steps | FFT vs p_rgh RMS (Pa) | East RMS (mm/s) | Up RMS (mm/s) |
|---|---:|---:|---:|---:|
| [80 × 30](../validation/tank/volume-base.csv) | 1640 | 4.044 | 5.683 | 0.883 |
| [80 × 30 at half step](../validation/tank/volume-half.csv) | 3280 | 3.997 | 5.688 | 0.884 |
| [160 × 60](../validation/tank/volume-fine.csv) | 3280 | 2.359 | 5.983 | 0.327 |

The fine-grid maximum discrepancy between cached and direct spectral pressure was 0.02473 Pa. The larger differences from CFD include approximations in both models. A [separate probe check](../validation/tank/refinement.csv) compares cell values with bilinear interpolation of four neighbouring centres at the same 40 saved times against unstretched Airy theory. At 3280 steps, interpolated horizontal RMS rose from 6.113 to 6.273 mm/s with grid refinement. Neither time refinement nor centring the probe eliminated that discrepancy. An amplitude sweep and separate harmonic analysis are needed before attributing it to nonlinear flow, initialization or numerical bias.
