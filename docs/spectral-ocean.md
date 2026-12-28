# Directional spectral reference

Enable `okeanous/spectrum`. Each Band specifies one periodic square, resolution, significant height Hs, peak period Tp, enhancement γ, travel direction and seed. The default is 64², 128 m, 1 m, 5 s, 3.3, +Z, seed 42. The native demonstration rotates the primary system to 75° and adds a 256 m swell with Hs 0.65 m, Tp 8 s and direction 0.45 rad. The two contribute overlapping frequency ranges. They are independently seeded sea components, not a partition of a single spectrum.

For intrinsic angular frequency ω, peak ωp = 2π/Tp, use the JONSWAP shape

```text
σ = 0.07 below peak, 0.09 above
b = exp(−0.5 ((ω/ωp − 1)/σ)²)
S ∝ ω⁻⁵ exp(−1.25 (ωp/ω)⁴) γᵇ
W = S max(0,cos θ)⁴ (dω/dk) Δk²/k
```

θ is the angle to the specified travel direction. The Jacobian converts frequency-angle measure to Cartesian wavenumber cells. The isotropic cutoff excludes DC and Nyquist. Reject peaks outside [Δk, (N/2−1)Δk] after dispersion conversion. Normalize retained W to variance (Hs/4)². This preserves prescribed energy even when the retained shape is poorly resolved. Check peak bins and tails independently.

For each positive-going bin synthesize a complex coefficient with amplitude √(2W), uniform deterministic SplitMix64 phase and frequency ω + k·U. Take the real part of the inverse transform. One-sided spreading avoids opposite populated pairs in each tile. Fixed amplitudes reduce variance in validation. This differs from Gaussian random complex amplitudes. Hm0 = 4√m0 is a spectral estimate. Individual time series and empirical highest-third heights need not coincide.

`Band::wind_sea` uses a rounded fully developed Pierson–Moskowitz approximation Hs ≈ 0.22 U₁₀²/g, Tp ≈ 7.7 U₁₀/g and γ = 1. It has no fetch-limited growth or shallow-water correction. Use finite-depth dispersion with caution in shallow regimes.

```rust
use okeanous::{DVec2, Environment, OceanField, spectrum::{Band, Spectral}};
fn main() {
    let sea = Spectral::new(Environment::default(), &[Band::default()]).unwrap();
    let interval = sea.interval(1., 1.02).unwrap();
    println!("{:?}", interval.surface(DVec2::ZERO, 1.01).unwrap());
}
```

References include [Stewart's ocean-wave spectra](https://geo.libretexts.org/Bookshelves/Oceanography/Introduction_to_Physical_Oceanography_%28Stewart%29/16%3A_Ocean_Waves/16.4%3A_Ocean-Wave_Spectra), [Orcina's spectrum definitions](https://www.orcina.com/webhelp/OrcaFlex/Content/html/Waves%2CWavespectra.htm) and [RustFFT](https://docs.rs/rustfft/6.4.1/rustfft/).

## Alternative spectra and displacement

`Spectral::with_shape` also supports [TMA](https://www.estuary-guide.net/pdfs/fd1905_estproc_tr3.pdf), multiplying the frequency shape by tanh²(kh)/(1 + 2kh/sinh(2kh)), and a one-sided [Phillips](https://www.cg.tuwien.ac.at/courses/Rendering/Tessendorf_SIGGRAPH_Slides2001.pdf) law proportional to exp(−1/(kL)²) max(0,cos θ)²/k⁴ with L = U²/g. Both normalize to prescribed band variance. Phillips ignores γ and peak period. The finite grid imposes the high-frequency cutoff. `Spectral::observed` redistributes measured energy within each interval using directional weights. Overlapping bands and unresolved positive energy are rejected. See the [buoy comparison](../validation/buoy/README.md).

A choppy frame computes two extra inverse transforms per band with coefficients multiplied by iλk/|k|. Before exposing the forward map X = q + D(q), bound the displacement derivative using the largest adjacent differences along each grid axis. Sum the per-band Frobenius bounds and reject values ≥ 0.95. World queries invert with Newton iteration and a contraction fallback across derivative discontinuities. Slopes use the inverse transpose of the horizontal Jacobian. Parametric mesh points use the forward map directly. The lab falls back to a vertical surface when the chosen strength cannot be certified. The Hs normalization applies to the undisturbed Fourier coordinates.

## Fluid columns

The [engine guide](engine.md) covers direct spectral sampling, depth layers, rolling interpolation, counter-propagating regular modes and GPU batches. These use the same spectrum and phases as the vertical surface. `frame` and `choppy_frame` remain lightweight surface-only calls.

## Compute

The separate `okeanous-gpu` package uses persistent buffers and two WGSL passes per band. Check the downlevel compute flag, call `GpuBand::new`, then encode once and submit before the next clock update. The returned storage buffer contains row-major f32 elevation offsets. For resident cascades, surface normals and subsurface queries, use `GpuVolume` and `GpuProbes`. Direct Bevy render-graph integration remains open. Only the benchmark reads back to the CPU. Absolute f32 time eventually loses phase precision. The GPU comparison covers short times only.
