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
    assert_eq!(baseline.advance(0.008).unwrap(), 1);
    assert_eq!(sea.advance(0.008).unwrap(), 1);
    let report = sea.breaker_report().unwrap();
    assert_eq!(report.active, 30);
    assert!(report.dissipated_j > 0.);
    assert!(baseline.mechanical_energy_j() > sea.mechanical_energy_j());
    assert!(
        (baseline.mechanical_energy_j() - sea.mechanical_energy_j() - report.dissipated_j).abs()
            < 1e-10
    );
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
    assert!(sea.mechanical_energy_j() < 1e-20);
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

#[cfg(feature = "spectrum")]
mod coupled {
    use super::*;
    use okeanous::spectrum::Spectral;

    fn env() -> Environment {
        Environment {
            depth: 1.,
            ..Default::default()
        }
    }
    fn wave() -> Wave {
        Wave {
            wavelength: 32.,
            direction: DVec2::X,
            amplitude: 0.001,
            phase: 0.4,
            chop: 0.,
        }
    }

    #[test]
    fn phase_and_reflection_at_interior_gauge() {
        let ocean = Spectral::prescribed(env(), 16, 32., &[wave()]).unwrap();
        let period = TAU / ocean.bins().next().unwrap().omega;
        let grid = Grid {
            origin: DVec2::new(-5., 0.),
            ..tank(160, 16., Edge::Wall)
        };
        let p = grid.center(40, 0);
        for outlet in [Outlet::Radiating, Outlet::Wall] {
            let mut sea = Coastal::new(grid, env(), |_| water(1., 0.)).unwrap();
            sea.connect_spectrum(&ocean, period, outlet).unwrap();
            sea.advance(period * 2.).unwrap();
            let mut incoming = 0.;
            let mut reflected = 0.;
            let mut error = 0.;
            let mut reference = 0.;
            for _ in 0..100 {
                sea.advance(period * 0.01).unwrap();
                let c = sea.column(p).unwrap();
                let eta = ocean.surface(p, sea.seconds()).unwrap().position.y;
                let v = c.velocity().x / env().gravity.sqrt();
                incoming += (c.elevation() + v).powi(2);
                reflected += (c.elevation() - v).powi(2);
                error += (c.elevation() - eta).powi(2);
                reference += eta * eta;
            }
            let energy = sea.boundary_budget().unwrap().energy_j;
            assert!(energy[0] + energy[1] > sea.mechanical_energy_j());
            if outlet == Outlet::Wall {
                assert_eq!(energy[1], 0.);
            } else {
                assert!(energy[1] < 0.);
            }
            let reflection = (reflected / incoming).sqrt();
            let nrmse = (error / reference).sqrt();
            eprintln!("{outlet:?}: reflection {reflection:.6}, elevation relative RMS {nrmse:.6}");
            match outlet {
                Outlet::Wall => assert!(reflection > 0.85),
                Outlet::Radiating => assert!(reflection < 0.005 && nrmse < 0.02),
            }
        }
    }

    #[test]
    fn long_wave_selection_and_open_budget_with_moving_load() {
        let grid = Grid {
            size: [80, 16],
            edges: [Edge::Wall, Edge::Periodic],
            ..tank(80, 16., Edge::Wall)
        };
        let mut sea = Coastal::new(grid, env(), |_| water(1., 0.)).unwrap();
        let waves = [
            wave(),
            Wave {
                wavelength: 8.,
                ..wave()
            },
            Wave {
                direction: -DVec2::X,
                ..wave()
            },
        ];
        let ocean = Spectral::prescribed(env(), 16, 32., &waves).unwrap();
        let before = sea.volume();
        let selected = sea
            .connect_spectrum(&ocean, 0.5, Outlet::Radiating)
            .unwrap();
        assert_eq!(selected.modes, 1);
        assert!((selected.variance_fraction - 1. / 3.).abs() < 1e-14);
        sea.set_breaking(Some(Breaking::default())).unwrap();
        let load = MovingLoad {
            center: DVec2::new(4., 1.),
            velocity: DVec2::new(1., 0.3),
            radius: 0.8,
            peak_pa: 500.,
        };
        let reaction = sea.advance_loaded(2., &[load]).unwrap().reactions[0];
        let totals = sea.disconnect_spectrum().unwrap();
        let dv = totals.volume_m3.iter().sum::<f64>();
        assert!(dv.abs() > 1e-5 && (sea.volume() - before - dv).abs() < 1e-10);
        let momentum_error =
            (sea.momentum() + reaction - totals.impulse_ns.iter().sum::<DVec2>()).length();
        eprintln!(
            "open volume residual {:.3e} m³, momentum residual {momentum_error:.3e} N s",
            sea.volume() - before - dv
        );
        assert!(momentum_error < 1e-8);
        assert!(sea.boundary_budget().is_none());
        let closed = sea.volume();
        sea.advance(0.1).unwrap();
        assert!((sea.volume() - closed).abs() < 1e-10);
    }

    #[test]
    fn seeded_directional_inlet_replays_and_respects_transverse_period() {
        use okeanous::spectrum::{Band, Shape};
        let grid = Grid {
            size: [32, 64],
            origin: DVec2::new(-8., -16.),
            spacing: 0.5,
            edges: [Edge::Wall, Edge::Periodic],
        };
        let ocean = Spectral::with_shape(
            env(),
            &[Band {
                n: 16,
                length: 32.,
                hs: 0.08,
                period: 6.,
                toward: DVec2::new(1., 0.5),
                seed: 19,
                ..Default::default()
            }],
            Shape::Tma,
        )
        .unwrap();
        let mut short = Coastal::new(
            Grid {
                size: [32, 63],
                ..grid
            },
            env(),
            |_| water(1., 0.),
        )
        .unwrap();
        assert!(
            short
                .connect_spectrum(&ocean, 1., Outlet::Radiating)
                .is_err()
        );
        let mut sea = Coastal::new(grid, env(), |_| water(1., 0.)).unwrap();
        let stats = sea.connect_spectrum(&ocean, 1., Outlet::Radiating).unwrap();
        assert!(stats.modes > 1 && stats.variance_fraction > 0. && stats.variance_fraction < 1.);
        let before = sea.volume();
        sea.advance(0.75).unwrap();
        let mut replay = sea.clone();
        for run in [&mut sea, &mut replay] {
            run.advance(2.).unwrap();
        }
        let budget = sea.boundary_budget().unwrap();
        assert_eq!(replay.boundary_budget(), Some(budget));
        assert!(
            sea.columns()
                .iter()
                .zip(replay.columns())
                .all(|(a, b)| a.depth == b.depth && a.discharge == b.discharge)
        );
        assert!(sea.columns().iter().any(|c| c.velocity().y.abs() > 0.001));
        assert!((sea.volume() - before - budget.volume_m3.iter().sum::<f64>()).abs() < 1e-10);
        assert!((sea.momentum() - budget.impulse_ns.iter().sum::<DVec2>()).length() < 1e-7);
        eprintln!(
            "TMA inlet: {} modes, {:.4} variance retained",
            stats.modes, stats.variance_fraction
        );
    }

    #[test]
    fn invalid_boundaries_and_failed_substep_do_not_inject_water() {
        let mut sea = Coastal::new(tank(40, 8., Edge::Wall), env(), |_| water(1., 0.)).unwrap();
        let ocean = |e, w| Spectral::prescribed(e, 16, 32., &[w]).unwrap();
        for bad in [
            ocean(
                env(),
                Wave {
                    wavelength: 8.,
                    ..wave()
                },
            ),
            ocean(
                Environment {
                    current: DVec2::X,
                    ..env()
                },
                wave(),
            ),
            ocean(Environment { depth: 2., ..env() }, wave()),
        ] {
            assert!(sea.connect_spectrum(&bad, 0., Outlet::Wall).is_err());
        }
        let huge = ocean(
            env(),
            Wave {
                amplitude: 2.,
                phase: -TAU / 4.,
                ..wave()
            },
        );
        let initial = sea.connect_spectrum(&huge, 0., Outlet::Wall).unwrap();
        let before = sea.volume();
        assert_eq!(sea.advance(0.1), Err(Error::NoConvergence));
        assert_eq!(sea.seconds(), 0.);
        assert_eq!(sea.volume(), before);
        assert_eq!(sea.boundary_budget(), Some(initial));
    }
}

#[test]
fn physical_rise_filter_rejects_a_brief_compression() {
    let mut sea = Coastal::new(tank(40, 4., Edge::Wall), Environment::default(), |p| {
        water(if p.x < 2. { 1.5 } else { 1. }, 0.)
    })
    .unwrap();
    let mut raw = sea.clone();
    raw.set_breaking(Some(Breaking::default())).unwrap();
    sea.set_breaking(Some(Breaking {
        filter_s: 0.12,
        ..Default::default()
    }))
    .unwrap();
    sea.advance(0.008).unwrap();
    raw.advance(0.008).unwrap();
    assert_eq!(sea.breaker_report().unwrap().active, 0);
    assert_eq!(raw.breaker_report().unwrap().active, 1);
}
