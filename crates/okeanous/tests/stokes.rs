use okeanous::*;
use std::f64::consts::TAU;

fn wave(amplitude: f64) -> Wave {
    Wave {
        direction: DVec2::X,
        wavelength: 10.,
        amplitude,
        phase: TAU / 4.,
        chop: 0.,
    }
}

#[test]
fn bound_harmonic_and_limits() {
    let e = Environment {
        depth: 2000.,
        ..Default::default()
    };
    let sea = Stokes2::new(e, wave(0.2)).unwrap();
    let second = 0.5 * (TAU / 10.) * 0.2_f64.powi(2);
    assert!((sea.second_amplitude() - second).abs() < 1e-15);
    let y = |x: f64| sea.surface(DVec2::X * x, 0.).unwrap().position.y;
    assert!((y(0.) - 0.2 - second).abs() < 1e-14);
    assert!((y(5.) + 0.2 - second).abs() < 1e-14);
    let mean = (0..100).map(|i| y(i as f64 / 10.)).sum::<f64>() / 100.;
    assert!(mean.abs() < 1e-15);
    let bed = sea.sample(-DVec3::Y * e.depth, 0.).unwrap();
    assert_eq!(bed.fluid_velocity, Some(DVec3::ZERO));
    assert!(bed.gauge_pa.unwrap().is_finite());
    assert!(Stokes2::new(e, wave(0.4)).is_err());
    assert!(Stokes2::new(Environment { depth: 0.5, ..e }, wave(0.2)).is_err());
    assert!(
        Stokes2::new(
            e,
            Wave {
                chop: 0.1,
                ..wave(0.1)
            }
        )
        .is_err()
    );
}

#[test]
fn material_derivatives_and_bernoulli_close_through_second_order() {
    let env = Environment {
        level: 2.,
        depth: 1.8,
        current: DVec2::new(0.25, -0.3),
        ..Default::default()
    };
    let errors = [0.1, 0.05, 0.025].map(|a| {
        let sea = Stokes2::new(
            env,
            Wave {
                direction: DVec2::new(3., 4.),
                ..wave(a)
            },
        )
        .unwrap();
        let mut residual = DVec3::ZERO;
        let dt = 1e-5;
        for i in 0..32 {
            let t = i as f64 / 10.;
            let xz = DVec2::new(0.2, 0.8);
            let surf = sea.surface(xz, t).unwrap();
            let p = surf.position;
            let sample = sea.sample(p, t).unwrap();
            assert_eq!(sample.gauge_pa, Some(0.));
            assert!(!sea.sample(p + DVec3::Y * 1e-6, t).unwrap().wet);
            let bed = sea
                .sample(DVec3::new(p.x, env.level - env.depth, p.z), t)
                .unwrap();
            assert_eq!(bed.fluid_velocity.unwrap().y, 0.);
            let slip = (sample.fluid_velocity.unwrap() - surf.velocity.unwrap()).dot(surf.normal);
            let at = |dt: f64| sea.surface(xz + env.current * dt, t + dt).unwrap();
            let acc = (at(dt).velocity.unwrap() - at(-dt).velocity.unwrap()) / (2. * dt);
            assert!((acc - surf.acceleration.unwrap()).length() < 1e-8);

            let q = DVec3::new(p.x, env.level - 0.3, p.z);
            let sample = sea.sample(q, t).unwrap();
            let v = sample.fluid_velocity.unwrap();
            let acc = sample.fluid_acceleration.unwrap();
            let vel = |dt: f64| {
                sea.sample(q + v * dt, t + dt)
                    .unwrap()
                    .fluid_velocity
                    .unwrap()
            };
            let derivative = (vel(dt) - vel(-dt)) / (2. * dt);
            let pressure = |offset: DVec3| sea.sample(q + offset, t).unwrap().gauge_pa.unwrap();
            let grad = DVec3::from_array(
                [DVec3::X, DVec3::Y, DVec3::Z]
                    .map(|axis| (pressure(axis * dt) - pressure(-axis * dt)) / (2. * dt)),
            );
            let euler = grad / env.density + DVec3::Y * env.gravity + acc;
            residual = residual.max(DVec3::new(
                slip.abs(),
                (derivative - acc).length(),
                euler.length(),
            ));
        }
        residual
    });
    eprintln!("surface slip, material and Euler residuals: {errors:?}");
    for pair in errors.windows(2) {
        assert!((pair[1] / pair[0]).max_element() < 0.16);
    }
}
