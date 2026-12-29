#![cfg(feature = "coastal")]
use okeanous::{coastal::*, *};
use std::f64::consts::TAU;

fn tank(nx: usize, length: f64, edge: Edge) -> Grid {
    Grid {
        size: [nx, 1],
        origin: DVec2::ZERO,
        spacing: length / nx as f64,
        edges: [edge, Edge::Wall],
    }
}
fn water(depth: f64, u: f64) -> Column {
    Column {
        bed: -1.,
        depth,
        discharge: DVec2::X * (depth * u),
    }
}

#[test]
fn mixing_accounts_for_loss_and_conserves_momentum() {
    let grid = Grid {
        size: [40, 15],
        edges: [Edge::Periodic; 2],
        ..tank(40, 4., Edge::Periodic)
    };
    let env = Environment::default();
    let mut sea = Coastal::new(grid, env, |p| {
        let mut c = water(if p.x < 2. { 1.5 } else { 1. }, 0.);
        c.discharge.y = (p.x * 4.).sin();
        c
    })
    .unwrap();
    let mass = sea.volume();
    let momentum = sea.momentum();
    let mut baseline = sea.clone();
    assert!(
        sea.set_breaking(Some(Breaking {
            release: 1.,
            ..Default::default()
        }))
        .is_err()
    );
    assert!(sea.breaker_report().is_none());
    sea.set_breaking(Some(Breaking::default())).unwrap();
    let energy = |s: &Coastal| {
        s.columns()
            .iter()
            .map(|c| c.velocity().dot(c.discharge))
            .sum::<f64>()
            * 0.5
            * env.density
            * grid.spacing.powi(2)
    };
    assert_eq!(baseline.advance(0.008).unwrap(), 1);
    assert_eq!(sea.advance(0.008).unwrap(), 1);
    let report = sea.breaker_report().unwrap();
    assert_eq!(report.active, 30);
    assert!(report.dissipated_j > 0.);
    assert!((energy(&baseline) - energy(&sea) - report.dissipated_j).abs() < 1e-10);
    let mut replay = sea.clone();
    for s in [&mut sea, &mut replay] {
        s.advance(1.).unwrap();
        assert!((s.volume() - mass).abs() < 1e-11);
        assert!((s.momentum() - momentum).length() < 1e-9);
        assert!(s.breaker_report().unwrap().dissipated_j >= report.dissipated_j);
    }
    assert_eq!(sea.breaker_report(), replay.breaker_report());
}

#[test]
fn still_shore_does_not_trigger_breaking() {
    let mut sea = Coastal::new(tank(80, 4., Edge::Wall), Environment::default(), |p| {
        let bed = p.x - 2.;
        Column {
            bed,
            depth: (-bed).max(0.),
            ..Default::default()
        }
    })
    .unwrap();
    sea.set_breaking(Some(Breaking::default())).unwrap();
    sea.advance(1.).unwrap();
    assert_eq!(sea.breaker_report(), Some(BreakerReport::default()));
}

// Smooth right-running simple wave before characteristics intersect.
// u-2c is constant so the profile travels at the local speed 3c-2c0.
#[test]
fn nonlinear_steepening_converges_to_characteristics() {
    let env = Environment {
        depth: 1.,
        ..Default::default()
    };
    let c0 = env.gravity.sqrt();
    let h = |x: f64| 1. + 0.15 * (TAU * x / 8.).sin();
    let u = |depth: f64| 2. * c0 * (depth.sqrt() - 1.);
    let t = 0.9;
    let errors = [80, 160, 320].map(|n| {
        let grid = tank(n, 8., Edge::Periodic);
        let mut sea = Coastal::new(grid, env, |p| water(h(p.x), u(h(p.x)))).unwrap();
        sea.set_breaking(Some(Breaking::default())).unwrap();
        sea.advance(t).unwrap();
        assert_eq!(sea.breaker_report().unwrap().active, 0);
        let mut error = 0.;
        for (i, c) in sea.columns().iter().enumerate() {
            let x = grid.center(i, 0).x;
            let (mut l, mut r) = (x - 8., x);
            for _ in 0..60 {
                let m = (l + r) * 0.5;
                if m + t * (c0 + 1.5 * u(h(m))) < x {
                    l = m;
                } else {
                    r = m;
                }
            }
            error += (c.depth - h(l)).abs();
        }
        error / n as f64
    });
    eprintln!("nonlinear simple-wave MAE (m) {errors:?}");
    assert!(errors.windows(2).all(|pair| pair[1] < 0.65 * pair[0]));
    assert!(errors[2] < 0.005);
}
