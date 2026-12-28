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

#[test]
fn shoaling_snell_and_depth_limited_breaking() {
    let env = Environment::default();
    let profile: Vec<_> = (0..=400)
        .map(|i| (i as f64, 20.2 - 0.05 * i as f64))
        .collect();
    let ray = Transect::new(env, &profile, 1., 10., 0.45, 0.78).unwrap();
    let pts = ray.stations();
    let mut losses = 0.;
    for r in pts {
        assert_eq!(r.k.y, pts[0].k.y);
        let (omega, cg) = Environment {
            depth: r.depth,
            ..env
        }
        .dispersion(r.k.length());
        assert!((omega - PI / 5.).abs() < 1e-13);
        assert!(
            (r.power
                - env.density * env.gravity * r.height * r.height / 8. * cg * r.k.normalize().x)
                .abs()
                < 1e-10
        );
        losses += r.dissipated;
        assert!(r.height <= 0.78 * r.depth + 1e-12);
        assert!((pts[0].power - r.power - losses).abs() < 1e-9);
    }
    assert!(pts[320].height > pts[0].height && pts[320].k.to_angle() < 0.45);
    assert!(losses > 0.);
    assert!(!ray.sample(DVec3::new(400., -1., 0.), 1.).unwrap().wet);
    let p = DVec2::new(300.5, 1.);
    let y = |q| ray.surface(q, 2.).unwrap().position.y;
    let n = ray.surface(p, 2.).unwrap().normal;
    assert!(((y(p + DVec2::X * 1e-4) - y(p - DVec2::X * 1e-4)) / 2e-4 + n.x / n.y).abs() < 1e-8);
    eprintln!(
        "nearshore H at 4.2m {:.4}, first limited depth {:.3}, dissipated {:.2} W/m",
        pts[320].height,
        pts.iter().find(|r| r.dissipated > 0.).unwrap().depth,
        losses
    );
}

#[test]
fn two_moving_loads_leave_a_free_wake_and_balance_momentum() {
    let grid = Grid {
        size: [64, 32],
        origin: DVec2::ZERO,
        spacing: 0.25,
        edges: [Edge::Periodic; 2],
    };
    let mut sea = Coastal::new(
        grid,
        Environment {
            depth: 1.,
            ..Default::default()
        },
        |_| Column {
            depth: 1.,
            bed: -1.,
            ..Default::default()
        },
    )
    .unwrap();
    let first = MovingLoad {
        center: DVec2::new(14.8, 3.1),
        velocity: DVec2::new(4., 0.7),
        radius: 1.25,
        peak_pa: 650.,
    };
    let second = MovingLoad {
        center: DVec2::new(4., 4.),
        velocity: DVec2::new(-2., 0.),
        ..first
    };
    let before = sea.volume();
    assert!(
        sea.advance_loaded(
            1.,
            &[MovingLoad {
                radius: 0.3,
                ..first
            }]
        )
        .is_err()
    );
    assert_eq!(sea.seconds(), 0.);
    let mut repeat = sea.clone();
    let result = sea.advance_loaded(1., &[first, second]).unwrap();
    let rhs = repeat.advance_loaded(1., &[first, second]).unwrap();
    assert!(result.steps > 30);
    assert_eq!(result.reactions, rhs.reactions);
    assert!(result.reactions[0].dot(first.velocity) < 0.);
    assert!(result.reactions[1].dot(second.velocity) < 0.);
    assert!((sea.momentum() + result.reactions.iter().sum::<DVec2>()).length() < 1e-9);
    let peak = |s: &Coastal| {
        s.columns()
            .iter()
            .map(|c| c.elevation().abs())
            .fold(0., f64::max)
    };
    let forced = peak(&sea);
    sea.advance(0.5).unwrap();
    let free = peak(&sea);
    assert!(free > 0.001 && free < forced);
    assert!((before - sea.volume()).abs() < 1e-10);
    assert!((sea.momentum() + result.reactions.iter().sum::<DVec2>()).length() < 1e-9);
    eprintln!(
        "peak elevation magnitude forced {forced:.6} m, free {free:.6} m, reactions {:?}",
        result.reactions
    );
}
