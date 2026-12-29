# Numerical methods

For positive k, phase speed is ω/k. Differentiating the finite-depth relation gives group velocity g[tanh(kh) + kh sech²(kh)]/(2ω). Deep-water phase speed tends to √(g/k) and group speed to half that value. Both tend to √(gh) in shallow water.

## Inverse sampling

Solve for the drifted label u = q + Ut. Evaluate phase with q = u − Ut. Newton iteration starts at the requested horizontal point. Its 2 × 2 Jacobian is I − Σkr sin θ ddᵀ. Reject Σkr ≥ 0.95. This conservative norm bound leaves the smallest eigenvalue above 0.05 for accepted modes and precludes horizontal folds. It does not guarantee fast Newton convergence. Limit the solve to 16 evaluations, require horizontal residual below 10⁻¹⁰ m, and return NoConvergence on failure. Inputs are intended for local domains. Very large coordinates eventually exceed the absolute tolerance of f64.

## Discretization

Closed-form phase evolution has no explicit integration CFL restriction. Temporal sampling can still alias high frequencies. The FFT uses an unnormalized separable inverse with a transpose between dimensions, then periodic bilinear interpolation. Slopes are derivatives within a cell and can jump at edges. At a grid knot choose the forward cell. Interpolate slopes before normalizing in a cached time interval. Keep the step small compared to the shortest Doppler-shifted period. Resolve short waves with several cells per wavelength and check convergence by changing both extent and spacing.

Fixed inputs are repeatable on the same build and execution path. RustFFT selects machine-specific instructions. Transcendentals, shader approximations, FMA and hardware can change the low bits. Tests use absolute or relative tolerances across independent paths. CPU reference work is f64. GPU rendering uses f32.

## Wet and dry shallow water

Enable `coastal`. Store thickness h, bed elevation b and discharge q = hu. The source-free mass flux is q and momentum flux is q ⊗ u + gh²I/2. The bed contributes −gh∇b. `Coastal` uses a first-order unsplit Cartesian finite-volume step. [Hydrostatic reconstruction](https://www.sciencedirect.com/science/article/abs/pii/S0021999104005157) clips both face depths to the higher bed, retains the wet velocities and applies the hydrostatic flux difference on each side. A Rusanov flux shares mass transfer between neighbours. Use periodic or free-slip reflecting edges independently on X and Z.

The time step is bounded by 0.4 Δx / max(|u|∞ + √gh). Discharge below the 10⁻⁷ m wet cutoff is zeroed. Negative depth beyond 10⁻¹² m fails the step. Cell-centred samples require the exact current solver time. Dry cells report bed height with wet = false. The returned velocity is a horizontal depth average. Gradients across the wet front are approximate. Use `columns()` for whole-grid extraction. The prescribed bathymetry and initial discharge come from the initializer. This method diffuses short waves and captures bores without resolving vertical flow or overturning.

For a driven low-X edge, outgoing characteristics, conservative breaker mixing and energy accounting see the [spectral coupling experiment](surf.md).

## Slowly varying coastal transect

`coastal::Transect` propagates a regular wave in +X across parallel depth contours. For fixed intrinsic frequency solve dispersion by bisection at each station. Hold the alongshore wavenumber constant by Snell’s law. Integrate the positive shore-normal wavenumber by trapezoids. Interpolate height linearly and integrate the local linear wavenumber within each segment. The normal includes the height gradient.

Conserve P = ρgH² cg cos θ / 8 between stations until H exceeds γh. Cap the power there and carry the reduced power forward. This is a depth-limited dissipation estimate. See [shoaling](https://geo.libretexts.org/Bookshelves/Oceanography/Coastal_Dynamics_%28Bosboom_and_Stive%29/05%3A_Coastal_hydrodynamics/5.02%3A_Wave_transformation/5.2.02%3A_Shoaling) and [breaker index](https://geo.libretexts.org/Bookshelves/Oceanography/Coastal_Dynamics_%28Bosboom_and_Stive%29/05%253A_Coastal_hydrodynamics/5.02%253A_Wave_transformation/5.2.5%253A_Wave_breaking). Use positive depths, gradual slopes, zero current and a locally progressive wave. Turning points are rejected. No diffraction, setup, undertow, reflection or surf-zone calibration is included.
