#![cfg(feature = "spectrum")]
use okeanous::{spectrum::*, *};
#[test]
fn shapes_displace_and_invert() {
    let band = Band {
        toward: DVec2::new(0.8, 0.6),
        ..Default::default()
    };
    for shape in [Shape::Phillips { wind_m_s: 9. }, Shape::Jonswap, Shape::Tma] {
        let m = Spectral::with_shape(
            Environment {
                depth: 7.,
                ..Default::default()
            },
            &[band],
            shape,
        )
        .unwrap();
        let total = m.bins().map(|b| b.variance).sum::<f64>();
        assert!((total - 0.0625).abs() < 1e-12);
        let moment = m
            .bins()
            .map(|b| b.wavevector.normalize() * b.variance)
            .sum::<DVec2>()
            / total;
        assert!(moment.normalize().dot(band.toward) > 0.99);
        let f = m.choppy_frame(2., 0.55).unwrap();
        assert!(matches!(m.choppy_frame(2., 100.), Err(Error::Folding)));
        for i in 0..150 {
            let q = DVec2::new(i as f64 * 1.3 + 0.03, -3.2);
            let a = f.parametric_surface(q, 2.).unwrap();
            assert_eq!(a, f.forward(q));
            let p = DVec2::new(a.position.x, a.position.z);
            let b = f.surface(p, 2.).unwrap();
            assert!(a.position.distance(b.position) < 1e-9);
            for axis in [DVec2::X, DVec2::Y] {
                let d = axis * 1e-5;
                let tangent = (f.forward(q + d).position - f.forward(q - d).position) / 2e-5;
                assert!(tangent.dot(a.normal).abs() < 1e-8);
            }
        }
    }
}

#[test]
fn observed_bands_conserve_variance_or_reject_unresolved_input() {
    let low = Observation {
        low_hz: 0.15,
        high_hz: 0.25,
        density_m2_hz: 1.,
    };
    let high = Observation {
        low_hz: 0.25,
        high_hz: 0.35,
        density_m2_hz: 2.,
    };
    let build = |obs: &[Observation]| {
        Spectral::observed(Environment::default(), 64, 128., DVec2::X, 9, obs)
    };
    let model = build(&[low, high]).unwrap();
    for o in [low, high] {
        let m0 = model
            .bins()
            .filter(|b| (o.low_hz..o.high_hz).contains(&(b.omega / std::f64::consts::TAU)))
            .map(|b| b.variance)
            .sum::<f64>();
        assert!((m0 - o.density_m2_hz * (o.high_hz - o.low_hz)).abs() < 1e-12);
    }
    assert!(build(&[high, low]).is_err());
    assert!(
        build(&[
            low,
            Observation {
                low_hz: 0.9,
                high_hz: 1.,
                ..high
            }
        ])
        .is_err()
    );
    assert!(
        build(&[Observation {
            density_m2_hz: f64::NAN,
            ..low
        }])
        .is_err()
    );
}
