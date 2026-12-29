# Engine priorities

The current development build includes [second-order Stokes waves](wave-models.md#second-order-stokes-waves), [spectral boundary forcing and experimental breaking](surf.md), [spectral columns and moving loads](engine.md), GPU sampling, rolling CPU snapshots, a headless consumer check and [three external CFD comparisons](openfoam.md). No release has been published.

1. **Resolve velocity discrepancies.** Repeat the standing tank over decreasing amplitudes at fixed grid and step. Compare first-harmonic phase, amplitude, higher harmonics and initial transients. Then test a driven inlet and absorbing boundary with several gauges.
2. **Extend the environment.** Introduce spatially varying current profiles and time-integrated drift. Require continuity across transitions and preserve the uniform-current solution as a reference.
3. **Validate local coupling.** Test wake and force convergence over multiple grid sizes, Froude numbers and kernel widths. Compare with measured wakes. Measure reflection across incident angles and spectra before extending the fixed inlet to translating domains and two-way wave exchange.
4. **Extend compute.** Compare resident grid layouts and device interpolation for dense queries. Profile synchronization and memory before adding new backends. Maintain the scalar CPU comparison.
5. **Improve nearshore fidelity.** Separate numerical diffusion from breaking losses using higher-order reconstruction, a measured run-up benchmark and independent calibration of the rise-rate sensor. Evaluate dispersive closures on oblique-wave and shoaling cases. Reserve overturning and turbulence claims for validated free-surface solvers.
6. **Build independent datasets.** Expand the observational archive with separate calibration and validation sea states, directional information and uncertainty. Keep surrogate modeling optional.

Headset and presentation tests remain a separate [integration track](xr-integration.md).
