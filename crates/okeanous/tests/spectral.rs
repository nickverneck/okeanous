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
            let a = f.forward(q);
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
