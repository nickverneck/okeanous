use okeanous::*;
fn mode() -> Wave {
    Wave {
        direction: DVec2::new(2., -1.),
        wavelength: 8.,
        amplitude: 0.55,
        phase: 0.3,
        chop: 0.9,
    }
}
#[test]
fn dispersion_limits_and_group() {
    let e = Environment::default();
    for k in [0.0000001, 0.01, 1.] {
        let (w, cg) = e.dispersion(k);
        let dk = k * 1e-5;
        let fd = (e.dispersion(k + dk).0 - e.dispersion(k - dk).0) / (2. * dk);
        assert!((fd / cg - 1.).abs() < 1e-9);
        if k < 1e-6 {
            assert!((w / k - (e.gravity * e.depth).sqrt()).abs() < 1e-8)
        }
        if k == 1. {
            assert_eq!(w / k, (e.gravity / k).sqrt());
            assert!((cg * k / w - 0.5).abs() < 1e-12)
        }
    }
}
#[test]
fn inverse_derivatives_and_replay() {
    let e = Environment {
        current: DVec2::new(0.7, -0.3),
        ..Default::default()
    };
    let o = Analytical::new(
        e,
        &[
            mode(),
            Wave {
                direction: DVec2::Y,
                ..mode()
            },
        ],
    )
    .unwrap();
    for i in 0..500 {
        let t = i as f64 * 0.07;
        let q = DVec2::new(t - 5., t.sin());
        let f = |q, t| o.forward(q, t);
        let s = f(q, t);
        let xz = DVec2::new(s.position.x, s.position.z);
        let r = o.surface(xz, t).unwrap();
        assert_eq!(r, o.surface(xz, t).unwrap());
        assert!(s.position.distance(r.position) < 1e-9);
        let h = 1e-5;
        for d in [DVec2::X, DVec2::Y] {
            let tangent = (f(q + h * d, t).position - f(q - h * d, t).position) / (2. * h);
            assert!(s.normal.dot(tangent).abs() < 1e-8);
        }
        let (b, a) = (f(q, t - h), f(q, t + h));
        assert!(((a.position - b.position) / (2. * h)).distance(s.velocity.unwrap()) < 1e-8);
        assert!(
            ((a.velocity.unwrap() - b.velocity.unwrap()) / (2. * h))
                .distance(s.acceleration.unwrap())
                < 1e-8
        );
        assert!(s.normal.y > 0.);
    }
}
#[test]
fn hydrostatic_cube_and_limits() {
    let e = Environment::default();
    let flat = Analytical::new(e, &[]).unwrap();
    let mut samples = vec![];
    flat.batch(
        &[
            DVec3::NEG_Y * 2.,
            DVec3::NEG_Y,
            DVec3::Y,
            DVec3::NEG_Y * 101.,
        ],
        0.,
        &mut samples,
    )
    .unwrap();
    let force = pressure_force(&samples[0], -DVec3::Y).unwrap()
        + pressure_force(&samples[1], DVec3::Y).unwrap();
    assert_eq!(force, DVec3::Y * e.density * e.gravity);
    assert!(samples[2..].iter().all(|s| !s.wet && s.gauge_pa.is_none()));
    assert_eq!(
        Analytical::new(e, &[mode(); 3]).unwrap_err(),
        Error::Folding
    );
    assert_eq!(
        Analytical::new(e, &[mode()])
            .unwrap()
            .sample(DVec3::NEG_Y, 0.)
            .unwrap()
            .gauge_pa,
        None
    );
}
#[test]
fn sinusoid_travels_one_period() {
    let o = Analytical::new(
        Environment::default(),
        &[Wave {
            direction: DVec2::X,
            chop: 0.,
            phase: 0.,
            ..mode()
        }],
    )
    .unwrap();
    let m = o.modes()[0];
    let period = std::f64::consts::TAU / m.omega;
    for n in 0..5 {
        let s = o.surface(DVec2::ZERO, period * (0.75 + n as f64)).unwrap();
        assert!((s.position.y - m.amplitude).abs() < 1e-12);
    }
}

#[test]
fn steep_single_mode_is_invertible() {
    let wave = Wave {
        amplitude: 0.949,
        wavelength: std::f64::consts::TAU,
        chop: 1.,
        direction: DVec2::X,
        phase: 0.,
    };
    let field = Analytical::new(Environment::default(), &[wave]).unwrap();
    for i in 0..2048 {
        let q = DVec2::X * (i as f64 * wave.wavelength / 2048.);
        let p = field.forward(q, 0.).position;
        let recovered = field.surface(DVec2::X * p.x, 0.).unwrap();
        assert!(p.distance(recovered.position) < 3e-9);
    }
}

#[test]
fn airy_column_and_pressure_load() {
    use okeanous::interaction::*;
    let env = Environment {
        depth: 5.,
        current: DVec2::new(0.2, 0.),
        ..Default::default()
    };
    let w = Wave {
        chop: 0.,
        amplitude: 0.1,
        direction: DVec2::X,
        phase: std::f64::consts::FRAC_PI_2,
        ..mode()
    };
    let sea = Airy::new(env, &[w]).unwrap();
    let surface = sea.sample(DVec3::Y * 0.1, 0.).unwrap();
    assert!(surface.gauge_pa.unwrap().abs() < 1e-10);
    let m = sea.geometry().modes()[0];
    assert!(
        (surface.fluid_velocity.unwrap().x - 0.2 - 0.1 * m.omega / (5. * m.k).tanh()).abs() < 1e-12
    );
    let bottom = sea.sample(-5. * DVec3::Y, 0.).unwrap();
    assert!(
        (bottom.gauge_pa.unwrap() / (env.gravity * env.density) - 5. - 0.1 / (5. * m.k).cosh())
            .abs()
            < 1e-12
    );
    assert!(
        sea.sample(-5. * DVec3::Y, 1.)
            .unwrap()
            .fluid_velocity
            .unwrap()
            .y
            .abs()
            < 1e-13
    );
    let flat = Airy::new(env, &[]).unwrap();
    let patch = Patch {
        center: DVec3::new(2., -1., 0.),
        outward_area: -DVec3::Y,
    };
    let load = integrate(&flat, &[patch], DVec3::ZERO, 0.)
        .unwrap()
        .unwrap();
    assert_eq!(load.moment.z, 2. * env.gravity * env.density);
    assert_eq!(
        submerged_volume(&flat, &[(DVec3::NEG_Y, 1.), (DVec3::Y, 2.)], 0.).unwrap(),
        1.
    );
    let tide = tide(
        env,
        &[Constituent {
            amplitude_m: 1.,
            period_s: 12. * 3600.,
            phase: 0.,
            current_amplitude: DVec2::Y,
        }],
        21600.,
    )
    .unwrap();
    assert_eq!(tide.depth, 4.);
    assert_eq!(tide.level - tide.depth, -5.);
}
