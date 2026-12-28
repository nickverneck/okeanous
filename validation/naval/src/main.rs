//! Optional compatibility probe. Only this check requires the sibling Naval SDK.
use naval_okeanous::OceanRef;
use naval_sdk::{Design, Environment, Resolution, Simulation, V};
use okeanous::{
    OceanField,
    spectrum::{Band, Spectral},
};

fn main() -> naval_sdk::Result<()> {
    let model = Spectral::new(
        okeanous::Environment {
            depth: 24.,
            ..Default::default()
        },
        &[Band {
            hs: 0.4,
            ..Default::default()
        }],
    )
    .unwrap();
    let levels = [0., 0.25, 0.5, 1., 2., 4., 8., 16., 24.];
    let field = model.volume_frame(0., &levels).unwrap();
    let wind = V::X * 6.;
    let adapter = OceanRef {
        field: &field,
        wind,
    };
    let probe = V::new(0.3, -1.1, 2.);
    let actual = adapter.sample(probe, 0.)?;
    let expected = field.sample(probe, 0.).unwrap();
    assert!(actual.fluid_velocity.is_some() && actual.gauge_pa.is_some());
    assert_eq!(actual.fluid_velocity, expected.fluid_velocity);
    assert_eq!(actual.gauge_pa, expected.gauge_pa);
    assert!(adapter.sample(probe, 1.).is_err());
    let mut sim = Simulation::new(Design::monohull().build(Resolution::LIVE)?, &adapter)?;
    let initial = sim.state.cg;
    let mut stream = model.volume_stream(0., 0.05, &levels).unwrap();
    for _ in 0..150 {
        let end = stream.times()[1];
        if sim.state.seconds > end {
            stream.advance(end + 0.05).unwrap();
        }
        let sea = OceanRef {
            field: stream.interval(),
            wind,
        };
        sim.step(&sea, 0.01)?;
    }
    assert!(sim.state.cg.is_finite() && sim.state.cg.distance(initial) > 1e-4);
    println!(
        "Adapter pressure and velocity matched. 150 steps, {:.3} s, CG displacement {:.5} m",
        sim.state.seconds,
        sim.state.cg.distance(initial)
    );
    Ok(())
}
