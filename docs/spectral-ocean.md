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

`Band::wind_sea` uses a rounded fully developed Pierson–Moskowitz approximation Hs ≈ 0.22 U₁₀²/g, Tp ≈ 7.7 U₁₀/g and γ = 1. It has no fetch-limited growth or shallow-water correction. Use finite-depth dispersion with caution in shallow regimes. Phillips-style k-space shaping, TMA correction, horizontal spectral displacement with inversion and GPU FFTs are future comparisons.

```rust
use okeanous::{DVec2, Environment, OceanField, spectrum::{Band, Spectral}};
fn main() {
    let sea = Spectral::new(Environment::default(), &[Band::default()]).unwrap();
    let interval = sea.interval(1., 1.02).unwrap();
    println!("{:?}", interval.surface(DVec2::ZERO, 1.01).unwrap());
}
```

References include [Stewart's ocean-wave spectra](https://geo.libretexts.org/Bookshelves/Oceanography/Introduction_to_Physical_Oceanography_%28Stewart%29/16%3A_Ocean_Waves/16.4%3A_Ocean-Wave_Spectra), [Orcina's spectrum definitions](https://www.orcina.com/webhelp/OrcaFlex/Content/html/Waves%2CWavespectra.htm) and [RustFFT](https://docs.rs/rustfft/6.4.1/rustfft/).
