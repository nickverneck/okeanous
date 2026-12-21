# Fluid-body contract

Take a reference to `dyn OceanField` and use the application's simulation timestamp. Coordinates are local SI world coordinates. The external body solver transforms its geometry and velocities into this frame. Query displaced XZ positions with `surface`, or each three-dimensional patch centre with `sample` or `batch`. Query `capabilities` before choosing a force model. The sample reports wetness, even when pressure and velocity are unavailable.

```rust
use okeanous::{Analytical, DVec3, Environment, OceanField, pressure_force};

fn main() {
    let sea = Analytical::new(Environment::default(), &[]).unwrap();
    let bottom = sea.sample(DVec3::NEG_Y, 0.).unwrap();
    // An outward-facing horizontal bottom patch, one square metre.
    let force = pressure_force(&bottom, DVec3::NEG_Y).unwrap();
    assert_eq!(force, DVec3::Y * 1025. * 9.81);
}
```

For resolved patches sum −p A n and moments (x − centre) × force after clipping against the waterline. Dry patches contribute zero. A missing wet pressure must be handled explicitly. Integrate either absolute pressure on both sides or consistently referenced gauge pressure. Form relative flow as fluid velocity minus the body's point velocity when the field supports it. A moving surface label velocity cannot substitute for a fluid sample at depth.

The caller owns displaced volume, mass, inertia, contact geometry, stability, propulsion and the rigid-body time integrator. The lab cubes have prescribed XZ and follow height and normal directly. They demonstrate registration and have no buoyancy dynamics. No flow feedback occurs.

`interaction::integrate` consumes pre-clipped patches and a moment origin. It returns None when wet pressure is unavailable. `submerged_volume` classifies volume quadrature points by wetness. Resolution, clipping and convergence remain the caller’s responsibility. `Airy::geometry` exposes an analytical render field matching the sampled free surface.

For local two-way coupling, `coastal::MomentumSink::impulse` takes the impulse **on the water** in N·s and returns the opposite impulse for the body. Apply it exactly once. `Coastal::drag` implements a single-cell implicit quadratic drag step at prescribed body velocity. Split area over wet cells and limit steps for the body integrator. `displace` moves volume and its momentum between cells. Advance the solver after applying the sources. See the [coupled flume](../apps/ocean-lab/src/coast.rs). Measure integrated impulse, displaced volume and boundary flux before accepting wake feedback. Keep hull generation and interpretation of resistance in the Naval SDK.
