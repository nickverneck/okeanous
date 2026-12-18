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
