# Offshore waves and a local beach

Enable `coastal` and `spectrum` together. A spectral field can drive the incoming waves of a fixed, nonlinear shallow-water grid. The grid evolves its own elevation, depth-averaged velocity, wet front and pressure-load response. Sample the grid inside the local domain at `sea.seconds()`. The offshore spectrum remains prescribed. The two solvers exchange no wake feedback, and there is no automatic rendering seam or blending of pressure fields.

![Surface elevation over time, front profile and energy removed by mixing](../validation/surf.png)

## Run the experiment

```sh
./dev surf > target/surf.csv
python3 validation/plot_surf.py target/surf.csv
cargo test --release --locked -p okeanous --features spectrum,coastal --test surf -- --nocapture
```

The [complete Rust example](../crates/okeanous/examples/surf.rs) runs headless. The plot requires NumPy and Matplotlib. The CSV contains 416,000 rows with mixing off and on at 0.10 m spacing. Each snapshot includes time, cell centres, bed, depth, X velocity, viscosity and cumulative mixing loss per metre of width. The last field repeats the transect total at each cell. Diagnostics for all four grids go to stderr.

## Boundary contract

1. Create a `Coastal` grid with X walls and at least two X cells. Set all low-X beds to level minus the spectral depth. The fields must agree on level, gravity, density and reference depth. Both prescribed currents must be zero. The grid can develop currents dynamically.
2. Call `sea.connect_spectrum(&offshore, ramp_seconds, Outlet::Radiating)` or use `Outlet::Wall` for a beach at high X. The returned budget reports the number of retained modes and fraction of offshore variance. A successful connection resets that budget. The original grid definition stays unchanged.
3. Optionally call `sea.set_breaking(Some(Breaking::default()))`. Advance with `advance` or `advance_loaded`. Read `boundary_budget()`, `breaker_report()` and the row-major `eddy_viscosity()` map. To close both ends use `disconnect_spectrum()`. Passing `None` to `set_breaking` drops the detector and its counters.
4. Use wet, subcritical open edges. A dry or supercritical characteristic state returns `Error::NoConvergence` before committing that substep. Earlier substeps in the same call can already have advanced. Clone before advancing if an application needs rollback of a whole call.

Only nonzero modes traveling toward +X within 45° of normal, kh ≤ 0.5 and at least 16 cells per wavelength pass the inlet filter. This is an implementation choice to limit dispersion and resolution error. A periodic Z span must fit a whole number of alongshore cycles for each retained mode. A mismatch or empty selection returns `Error::Invalid`. No energy is redistributed. The seeded TMA test retained 6 modes and 45.85% of variance. It reproduced identical depth, discharge and flux budgets after cloning mid-run.

The inlet copies the selected bins. At each CFL substep it evaluates elevation at the X face and each Z centre, with the original world-space phase and intrinsic frequency σ. Each component contributes horizontal depth-mean velocity d ση/(kh), obtained by integrating its linear orbital velocity over mean depth h. Multiply both signals by sin²(π τ/2) for elapsed ramp fraction τ clamped to [0,1]. A zero ramp starts at full amplitude. The spectral cost scales with retained modes times boundary rows.

Use the [shallow-water characteristic invariants](https://www.clawpack.org/riemann_book/html/Shallow_water.html) u ± 2√(gh), with u positive toward +X. At low X take the plus invariant and transverse velocity from the forcing and the minus invariant from the interior. At a radiating high-X edge take the minus invariant from still water over the local bed and extrapolate the other invariant and transverse velocity. Reconstruct a ghost state and include its speed in the CFL limit. This local radiation condition is approximate, particularly at oblique incidence. The domain uses the existing [hydrostatic reconstruction and Rusanov flux](numerical-methods.md).

The budget integrates the same two X face fluxes used by the update. Each sign is positive into the domain. Impulses include hydrostatic thrust. With a flat bed and periodic Z, compare momentum change plus body reactions against the sum of boundary impulses. Bed slopes, dry thresholds and side walls can contribute additional impulses.

## Experimental breaking and energy

The rise-rate trigger is adapted from the [FUNWAVE eddy-viscosity discussion](https://fengyanshi.github.io/build/html/wavebreaking.html). This implementation mixes velocity conservatively on wet faces. It uses the nonlinear shallow-water equations throughout and makes no claims about rollers or turbulence.

- Compute the post-flux minus pre-flux depth divided by the CFL step. For a positive filter time T, relax the stored rate toward this value with weight 1 − exp(−Δt/T). Clear history on a dry transition.
- Activate at rise rate r ≥ onset √(gh) using the previous depth. Remain active down to release √(gh). Default onset is 0.65, release 0.15, filter time zero and mixing coefficient δ = 1.2. These are adjustable starting values. The beach experiment uses 0.30, 0.10 and 0.12 s respectively to test a filtered sensor.
- Use ν = δ² h r with updated depth in active cells. Across a wet pair a,b use arithmetic mean viscosity and harmonic mean depth for diffusion of velocity. Two opposite half sweeps reduce order bias. In each half sweep transfer discharge hₐhᵦ/(hₐ+hᵦ) (1 − exp(−ν Δt/Δx²)) (uᵦ−uₐ) to a and its opposite to b. This is the exact frozen pair update. Each exchange conserves momentum and can only decrease kinetic energy. The splitting error still depends on resolution.
- Sum the kinetic loss of these exchanges in `dissipated_j`. Activations count cell transitions. Compression from wakes and bores can also trigger them. The rate filter reduces transient sensitivity but does not establish grid convergence.

For the whole grid `mechanical_energy_j()` integrates ρ[h|u|²/2 + gh²/2 + gh(b−level)] relative to still water over bed b. Boundary energy uses a Rusanov estimate with physical flux ρ qₓ[|u|²/2 + g(η−level)] where η is absolute surface elevation. For an initially still grid without external work, estimate total loss from net energy input minus stored energy. This includes shock dissipation, numerical damping and wet/dry effects. With moving loads the budget also requires external work.

## Validation results

A right-running simple wave of initial depth 1 + 0.15 sin(2πx/8) m evolves with u = 2(√(gh) − √g) for 1 m reference depth. Invert the characteristic x = x₀ + (u+c)t by bisection at 0.9 s before intersection. Mean depth errors for 80, 160 and 320 cells were 6.29, 3.21 and 1.62 mm, consistent with first-order convergence.

In a 16 m tank with 1 m mean depth, Δx = 0.10 m and a 1 mm amplitude, 32 m incident wave, the gauge 4.05 m from the inlet gave **0.915% relative RMS elevation error** against the offshore signal. During the third period the RMS ratio of η−u√(h/g) to η+u√(h/g), with η relative to mean, was 0.000102 for radiation and 0.972948 for a wall. This is a linear reflection estimate at normal incidence. A separate 2D moving-load test closed volume within 7.4×10⁻¹⁴ m³ and horizontal momentum within 5.4×10⁻¹¹ N s.

The beach runs for 40 s. The 1 m bed starts rising at x = 16 m with slope 1/25. Still water ends at x = 41 m. The inlet ramps for 8 s and combines 24 m and 48 m wavelengths with amplitudes 0.100 and 0.025 m. The shore estimate is the farthest centre at least 1 mm wet, checked every 0.1 s. Normalize energy by the one-cell width. Times measure the solver with mixing on, excluding CSV output, in one native release run.

| Δx (m) | Peak shore X (m) | Total loss, mixing off (J/m) | Total loss, mixing on (J/m) | Mixing contribution (J/m) | Solver time (ms) |
|---:|---:|---:|---:|---:|---:|
| 0.200 | 46.100 | 3917.8 | 3917.8 | 0.0 | 34 |
| 0.100 | 46.650 | 3758.3 | 3781.2 | 359.8 | 131 |
| 0.050 | 46.875 | 3676.9 | 3709.5 | 1143.8 | 543 |
| 0.025 | 47.688 | 3635.9 | 3670.5 | 1726.3 | 2260 |

**The breaking contribution and shoreline have not converged.** Total loss changed by about 1% between the two finest grids. Coarse numerical diffusion can prevent activation entirely. The closure changes how the solver dissipates energy, so its contribution cannot be inferred by subtracting runs. These are numerical checks on synthetic waves. No experimental validation, overturning, spray or bottom friction is included.
