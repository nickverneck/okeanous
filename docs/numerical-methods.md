# Numerical methods

For positive k, phase speed is ω/k. Differentiating the finite-depth relation gives group velocity g[tanh(kh) + kh sech²(kh)]/(2ω). Deep-water phase speed tends to √(g/k) and group speed to half that value. Both tend to √(gh) in shallow water.

## Inverse sampling

Solve for the drifted label u = q + Ut. Evaluate phase with q = u − Ut. Newton iteration starts at the requested horizontal point. Its 2 × 2 Jacobian is I − Σkr sin θ ddᵀ. Reject Σkr ≥ 0.95. This conservative norm bound leaves the smallest eigenvalue above 0.05 for accepted modes and precludes horizontal folds. It does not guarantee fast Newton convergence. Limit the solve to 16 evaluations, require horizontal residual below 10⁻¹⁰ m, and return NoConvergence on failure. Inputs are intended for local domains. Very large coordinates eventually exceed the absolute tolerance of f64.

## Discretization

Closed-form phase evolution has no explicit integration CFL restriction. Temporal sampling can still alias high frequencies. The FFT uses an unnormalized separable inverse with a transpose between dimensions, then periodic bilinear interpolation. Slopes are derivatives within a cell and can jump at edges. At a grid knot choose the forward cell. Interpolate slopes before normalizing in a cached time interval. Keep the step small compared to the shortest Doppler-shifted period. Resolve short waves with several cells per wavelength and check convergence by changing both extent and spacing.

Fixed inputs are repeatable on the same build and execution path. RustFFT selects machine-specific instructions. Transcendentals, shader approximations, FMA and hardware can change the low bits. Tests use absolute or relative tolerances across independent paths. CPU reference work is f64. GPU rendering uses f32.

Future nearshore work should start with a conservative, well-balanced finite-volume shallow-water solver, positivity-preserving wetting and drying, and a CFL constraint using |u|+√(gh). Test lake at rest, mass and momentum budgets, dam break, shoaling and run-up. Evaluate dispersive Boussinesq models for swell and VOF for overturning waves. A depth-averaged solver cannot resolve overturning. Local particle or grid solvers require measured coupling and boundary errors before selection.
