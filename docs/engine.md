# Spectral columns and moving loads

The spectral solver predicts orbital flow across a uniform-depth sea. The shallow-water solver evolves a finite grid under moving pressure loads. The [spectral inlet](surf.md) can drive the local grid using incoming long waves. Sample one solver at a time to avoid double counting wave motion. The standalone [Stokes2 field](wave-models.md#second-order-stokes-waves) provides weakly nonlinear regular waves without a grid.

![Model outputs with depth and two wakes after load removal](../validation/engine.png)

## Which sampling path?

Enable `spectrum` on the core crate. All CPU paths use the object-safe `OceanField` interface. The same `sample` and `batch` calls work through a borrowed trait object.

| Input to the consumer | Work and fidelity |
|---|---|
| `&Spectral` | Direct f64 sum at arbitrary position and time. Use for sparse reference probes and convergence testing |
| `Spectral::frame(t)` | Low-cost height and normals on the periodic grid. No underwater data |
| `Spectral::volume_frame(t, levels)` | Same grid surface plus seven interpolated underwater quantities. Reuse at this timestamp for large batches |
| `Spectral::volume_interval(a, b, levels)` | Two cached frames. Reject times outside the closed interval |
| `Spectral::volume_stream(a, b, levels)` | Reuse work buffers and depth factors. Call `advance(next_end)` once per solver tick. Read `interval()` at the consumer rate |
| `okeanous_gpu::GpuVolume` | Resident f32 transforms and batched GPU queries. Data stays on the device until the application explicitly copies it |

```rust
use okeanous::{DVec3, Environment, Error, OceanField, spectrum::{Band, Spectral}};

fn main() -> Result<(), Error> {
    let env = Environment { depth: 24., ..Default::default() };
    let ocean = Spectral::new(env, &[Band::default()])?;
    let levels = [0., 0.25, 0.5, 1., 2., 4., 8., 16., 24.];
    let mut stream = ocean.volume_stream(0., 0.05, &levels)?;
    let points = [DVec3::new(3., -1., 0.), DVec3::new(-7., -5., 4.)];
    let mut samples = Vec::new();
    stream.interval().batch(&points, 0.025, &mut samples)?;
    for s in &samples {
        if let (Some(v), Some(a), Some(p)) =
            (s.fluid_velocity, s.fluid_acceleration, s.gauge_pa)
        {
            println!("velocity {v:?} m/s, acceleration {a:?} m/s², gauge {p} Pa");
        }
    }
    stream.advance(0.1)?;
    Ok(())
}
```

A stream owns both endpoints and borrows the spectral plan. Its next interval starts at the previous end. Use a monotonic simulation clock. Derive absolute times from tick indices where possible. Recreate the stream for a discontinuous seek. Pass the same field and timestamp to visualization, body and dataset consumers.

## Equations and limits

Use the [coordinate conventions](physics.md) and [spectral definitions](spectral-ocean.md). A component has amplitude a = √(2W), unit direction d, wavevector k d, intrinsic frequency σ = √(g k tanh kh), and phase θ = k d·x + φ − (σ + k d·U)t. Here h is depth, x the horizontal position and U the uniform current. Sum a cos θ for elevation η relative to mean level. `Spectral::prescribed` accepts the SDK's sine-phase waves and shifts phase by −π/2. It rejects chop, duplicate wavevectors, aliasing and off-grid components. Opposite directions can occupy separate bins, supporting standing waves.

At physical elevation y relative to mean, use stretched depth D = h(η − y)/(h + η). The surface maps to 0 and the bed to h. At each level define

```text
C = cosh(k(h−D)) / sinh(kh)
S = sinh(k(h−D)) / sinh(kh)
R = cosh(k(h−D)) / cosh(kh)
horizontal velocity     = U + Σ a σ C cos θ d
vertical velocity       =     Σ a σ S sin θ
horizontal acceleration =     Σ a σ² C sin θ d
vertical acceleration   =   − Σ a σ² S cos θ
wave pressure           = ρg Σ a R cos θ
gauge pressure          = wave pressure − ρg y
```

Acceleration is the first-order material derivative following the uniform current at a fixed stretched depth. The Doppler shift enters phase propagation. Using the shifted frequency in the orbital factors would change particle speeds under a Galilean transformation. Nonlinear self-advection and derivatives of the stretch are omitted. See [linear wave theory](https://geo.libretexts.org/Bookshelves/Oceanography/Coastal_Dynamics_%28Bosboom_and_Stive%29/11%253A_Appendix_A_-_Linear_wave_theory) and [Wheeler kinematic stretching](https://www.orcina.com/webhelp/OrcaFlex/Content/html/Waves%2CKinematicstretching.htm). Applying the stretched coordinate to the wave pressure is a modeling approximation that yields zero gauge pressure at the moving interface.

Small steepness, small elevation relative to depth and a steady spatially uniform current are assumed. Reject collapsed columns. Values in air and below bed are absent. Wave pressure can be negative. Add atmospheric pressure only for absolute pressure. Linear theory does not predict nonlinear impact loads, dissipation or overturning. Choppy spectral and Gerstner geometry have no corresponding column model here.

The CPU kernels evaluate scaled exponentials and use expm1 to reduce cancellation. Layer depths must increase strictly from zero to h. Resolve the near-surface decay of short waves with smaller intervals near zero. The cached solver uses four complex inverse transforms per layer per band, packing pairs of real fields with independent conjugate mirrors. It samples horizontally by periodic bilinear interpolation and vertically by linear interpolation. Between snapshots it first evaluates the interpolated free surface, classifies wetness and maps depth once for both endpoints. This avoids blending a missing dry value into wet pressure. Direct and cached fields agree at grid nodes and depth knots to floating-point accuracy. Check intermediate error by refining XZ, depth and time separately.

## Device path

Create a compute-capable wgpu device, check the downlevel compute flag and handle the constructor's limit errors. `GpuVolume::new(&device, &ocean, &levels)` builds persistent spectrum buffers, a shared transform scratch buffer and layered output across all cascades. Create batches once with `volume.probes(&device, count)`. Write one padded f32 vec4 (X, Y, Z, 0) per input to `positions()`. Call `volume.encode(&queue, &mut encoder, t)` once and then `probes.encode(&mut encoder)`. Submit before writing another timestamp. Later compute passes can use `results()` directly.

Each result consists of four f32 vec4s containing (normal, height), (velocity, gauge Pa), (acceleration, wave Pa), and (status, 0, 0, 0). Status 1 means wet, 0 dry, −1 invalid column. Ignore flow and pressure lanes unless status is 1. Float precision may change wetness at points extremely close to the interface. Keep positions and time local. Output uses 32 bytes per grid point per layer plus scratch sized for the largest cascade, mode buffers, descriptors and 80 bytes per query. The implementation has no temporal blending on the device. [The comparison harness](../crates/okeanous-gpu/examples/gpu_volume.rs) includes a complete dispatch and explicit validation readback.

## Moving sources

Enable `coastal`. Provide an array of `MovingLoad` values to `Coastal::advance_loaded`. The compact excess pressure is P max(0, 1 − r²/R²)³ in Pa. The solver evaluates its position at each substep midpoint and updates discharge by −h ∇p Δt/ρ after the homogeneous shallow-water step. The step is limited by the [wave CFL](numerical-methods.md), source travel of at most 0.4 cells and pressure acceleration. Use smooth loads spanning several cells. Each footprint plus one stencil cell must fit inside the domain, wrapping at periodic boundaries. The model skips dry cells and is intended for submerged support. A surface load represents a prescribed boundary forcing, separate from the ambient hydrostatic query.

Each returned horizontal reaction is Σ η ∇p ΔA Δt with η relative to the environment datum. On a fully wet flat periodic bed, the discrete gradient telescopes and this cancels the fluid impulse up to floating-point error. Sloping beds and solid boundaries exchange momentum independently. Forces at a wet/dry front require further validation. Update each body once per coupling interval with the returned impulse, then pass its new position and velocity to the next call. Use ordinary `advance` after removing loads. See the [two-mass example](../crates/okeanous/examples/wake.rs). This model generates long-wave disturbances. It leaves near-body viscosity, dispersive wakes, rigid-body dynamics and geometry-specific pressure inference to other models.

## API compatibility

`Sample` adds optional `fluid_acceleration` and `wave_pressure_pa`. `Capabilities` adds `fluid_acceleration` and `wave_pressure`. External struct literals and exhaustive destructuring need these fields. Use None and false for unsupported values. `Surface::acceleration` remains a label derivative. `hydrostatic` indicates a purely hydrostatic law and can be false when `gauge_pa` is present. Existing callers reading just velocity and pressure continue to work. The application owns conversion to external coordinate frames.
