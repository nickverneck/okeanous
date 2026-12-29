# Analytical waves

For horizontal label q, unit direction d, wavenumber k = 2π/λ, amplitude a, chop factor Q, horizontal radius r = Qa, and time t, define

```text
ω² = g k tanh(kh)
θ = k d·q − ωt + φ
horizontal = q + Ut + Σ r d cos θ
vertical   = level + Σ a sin θ
```

The drift U is uniform. Empty modes mean flat water. Q = 0 gives linear sinusoidal displacement. Q = 1 gives a circular trajectory in the current frame. Superposed Gerstner modes with an adjustable radius and finite-depth dispersion are a kinematic approximation. This model does not solve nonlinear free-surface boundary conditions or predict dissipation, undertow, surf-zone motion or exact finite-depth particle orbits.

Let B = (r dₓ cos θ, a sin θ, r d_z cos θ). Then velocity following q is U − ΣωB′ and acceleration is −Σω²B, including U only in the horizontal velocity. The tangent along coordinate j is eⱼ + Σk dⱼ B′. Normalize the Z tangent crossed with the X tangent for the upward normal. Surface velocity can have horizontal components even at a fixed query location.

`Analytical::forward` evaluates a label. `OceanField::surface` finds the label for a specified world location. Rendering evaluates the forward map on a tessellation. Markers use the inverse map. Their centres track a mathematical surface that is piecewise approximated by triangles on screen.

See Stewart's [linear wave theory](https://geo.libretexts.org/Bookshelves/Oceanography/Introduction_to_Physical_Oceanography_%28Stewart%29/16%3A_Ocean_Waves/16.1%3A_Linear_Theory_of_Ocean_Surface_Waves) and Finch's [Gerstner rendering discussion](https://developer.nvidia.com/gpugems/gpugems/part-i-natural-effects/chapter-1-effective-water-simulation-physical-models).

## Second-order Stokes waves

`Stokes2::new(env, wave)` implements `OceanField` without optional features. Use a single positive-amplitude progressive wave, zero chop, steady uniform current and a horizontal bed. The second harmonic travels with the fundamental. Adding a second independent Airy mode would introduce its own dispersion. This model keeps zero mean elevation and omits mean set-down. See the [Aqwa Theory Manual, regular waves](https://ansyshelp.ansys.com/public/Views/Secured/corp/v261/en/pdf/Aqwa_Theory_Manual.pdf#page=21) and [Stokes phase and elevation equations](https://journals.ametsoc.org/view/journals/phoc/54/5/JPO-D-23-0247.1.xml).

In the uniform-current frame use horizontal position x, elevation y relative to mean, and depth h. Subtract π/2 to convert the SDK sine phase to cosine. Here Φ is the velocity potential and σ is the intrinsic linear angular frequency.

```text
θ = k d·x − σt + φ − π/2
s = tanh(kh)
b = k a² (3 − s²) / (4 s³)
η = a cos θ + b cos 2θ
Φ = a σ/k cosh(k(y+h))/sinh(kh) sin θ
    + 3 a² σ/8 cosh(2k(y+h))/sinh⁴(kh) sin 2θ
```

Velocity is U + ∇Φ. Evaluate the hyperbolic ratios with scaled exponentials at physical height. Material acceleration includes first-order self-advection and the local derivatives through second order. For gauge pressure form B(y) = (σ/k) d·∇Φ − |∇Φ₁|²/2, where Φ₁ is the first term. Return ρ[g(η−y) + B(y) − B(η)]. This enforces zero gauge pressure on the surface by removing a constant and a residual of third order. Report wave pressure relative to the mean hydrostatic column. Surface derivatives follow a horizontal label drifting with U. Particle motion is available separately through `sample`.

The constructor requires ka ≤ 0.2 and b/a ≤ 0.2 as conservative implementation limits. Neither bound predicts breaking. This weakly nonlinear expansion excludes crossing-wave interactions, overturning and shallow bores. Use the [coastal grid](surf.md) for nonlinear long waves on a beach.

### Order check

Run `cargo test --release -p okeanous --test stokes -- --nocapture`. In a 1.8 m column with wavelength 10 m and oblique propagation, the following peak residuals were measured at 32 times. Spatial and temporal central differences use increments of 10⁻⁵ m and 10⁻⁵ s. Halving amplitude should reduce a cubic remainder by about eight. The test permits ratios up to 0.16 to allow higher-order terms and finite differencing.

| Amplitude (m) | Surface normal slip (m/s) | Material acceleration error (m/s²) | Euler residual (m/s²) |
|---:|---:|---:|---:|
| 0.100 | 0.004365 | 0.003897 | 0.011315 |
| 0.050 | 0.000527 | 0.000480 | 0.001356 |
| 0.025 | 0.000065 | 0.000060 | 0.000166 |

These are analytical consistency checks. No independent physical measurements were used.
