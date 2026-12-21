#![cfg(feature = "coastal")]
use okeanous::{coastal::*, *};
use std::f64::consts::PI;

fn grid(n: usize) -> Grid {
    Grid {
        size: [n, 5],
        origin: DVec2::ZERO,
        spacing: 8. / n as f64,
        edges: [Edge::Wall; 2],
    }
}
#[test]
fn still_lake_steps_and_shore() {
    let mut sea = Coastal::new(grid(80), Environment::default(), |p| {
        let bed = 0.3 * p.x - 2. + 0.1 * (p.x * 5. + p.y).sin();
        Column {
            bed,
            depth: (-bed).max(0.),
            ..Default::default()
        }
    })
    .unwrap();
    let v = sea.volume();
    sea.advance(1.).unwrap();
    assert!((v - sea.volume()).abs() < 1e-11);
    for c in sea.columns() {
        assert!(c.velocity().length() < 1e-11);
    }
    assert!(
        !sea.sample(DVec3::new(7.99, 0., 0.1), sea.seconds())
            .unwrap()
            .wet
    );
    assert!(sea.column(DVec2::new(-0.01, 0.)).is_err());
    assert_eq!(sea.surface(DVec2::ZERO, 0.), Err(Error::OutsideTime));
}
#[test]
fn bore_wets_dry_bed_without_mass_loss() {
    let mut sea = Coastal::new(grid(100), Environment::default(), |p| Column {
        depth: if p.x < 2. { 1. } else { 0. },
        ..Default::default()
    })
    .unwrap();
    let v = sea.volume();
    sea.advance(0.65).unwrap();
    assert!(sea.column(DVec2::new(3., 0.1)).unwrap().depth > 0.02);
    assert!(sea.columns().iter().all(|c| c.depth >= 0.));
    assert!((v - sea.volume()).abs() < 1e-10);
}
#[test]
fn reaction_displacement_and_periodic_budget() {
    let mut sea = Coastal::new(
        Grid {
            edges: [Edge::Periodic; 2],
            ..grid(40)
        },
        Environment::default(),
        |_| Column {
            depth: 1.,
            bed: -1.,
            ..Default::default()
        },
    )
    .unwrap();
    let v = sea.volume();
    let p = DVec2::new(1., 0.1);
    let reaction = sea.drag(p, DVec2::new(2., 0.1), 0.4, 0.02).unwrap();
    assert!(reaction.x < 0.);
    sea.displace(p, p + DVec2::X, 0.01).unwrap();
    assert!(sea.displace(p, p + DVec2::X, 9.).is_err());
    sea.advance(0.4).unwrap();
    assert!((sea.momentum() + reaction).length() < 1e-9);
    assert!((v - sea.volume()).abs() < 1e-11);
    let s = sea
        .sample(DVec3::new(2., -0.6, 0.1), sea.seconds())
        .unwrap();
    assert!(s.fluid_velocity.unwrap().length() > 1e-5);
    assert!((s.gauge_pa.unwrap() - (s.surface.position.y + 0.6) * 1025. * 9.81).abs() < 1e-9);
}
fn error(n: usize) -> f64 {
    let mut g = grid(n);
    g.size[1] = 1;
    let mut sea = Coastal::new(g, Environment::default(), |p| Column {
        bed: -1.,
        depth: 1. + 1e-5 * (PI * p.x / 8.).cos(),
        ..Default::default()
    })
    .unwrap();
    sea.advance(16. / 9.81_f64.sqrt()).unwrap();
    sea.columns()
        .iter()
        .enumerate()
        .map(|(i, c)| (c.elevation() / 1e-5 - (PI * g.center(i, 0).x / 8.).cos()).abs())
        .sum::<f64>()
        / n as f64
}
#[test]
fn standing_wave_converges() {
    let errors = [40, 80, 160].map(error);
    println!("one-period normalized mean absolute errors {errors:?}");
    for pair in errors.windows(2) {
        assert!(pair[1] < 0.63 * pair[0]);
    }
}
