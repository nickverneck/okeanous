#![cfg(feature = "spectrum")]
use okeanous::{interaction::*, spectrum::*, *};
use std::f64::consts::{FRAC_PI_2, TAU};

fn modes() -> [Wave; 3] {
    [
        ([1., 0.], 0.12, 0.7),
        ([-1., 0.], 0.08, FRAC_PI_2),
        ([3., -4.], 0.042, 1.4),
    ]
    .map(|(d, amplitude, phase)| {
        let direction = DVec2::from(d);
        Wave {
            direction,
            amplitude,
            phase,
            chop: 0.,
            wavelength: 32. / direction.length(),
        }
    })
}
fn compare(a: Sample, b: Sample) {
    assert!(a.wet && b.wet);
    assert!((a.surface.position.y - b.surface.position.y).abs() < 1e-11);
    assert!((a.gauge_pa.unwrap() - b.gauge_pa.unwrap()).abs() < 1e-7);
    assert!((a.wave_pressure_pa.unwrap() - b.wave_pressure_pa.unwrap()).abs() < 1e-7);
    assert!(
        a.fluid_velocity
            .unwrap()
            .distance(b.fluid_velocity.unwrap())
            < 1e-11
    );
    assert!(
        a.fluid_acceleration
            .unwrap()
            .distance(b.fluid_acceleration.unwrap())
            < 1e-11
    );
}
#[test]
fn prescribed_grid_matches_airy_and_direct() {
    let env = Environment {
        level: 2.,
        depth: 6.,
        current: DVec2::new(0.4, -0.23),
        ..Default::default()
    };
    let waves = modes();
    let reference = Airy::new(env, &waves).unwrap();
    let sea = Spectral::prescribed(env, 32, 32., &waves).unwrap();
    let layers = [0., 0.5, 2., 6.];
    for t in [-1., 0., 8.02] {
        let volume = sea.volume_frame(t, &layers).unwrap();
        let base = sea.frame(t).unwrap();
        for j in -6..6 {
            let p = DVec2::new(j as f64, 3.);
            let h = volume.surface(p, t).unwrap();
            assert_eq!(base.surface(p, t).unwrap(), h);
            for d in layers {
                let mut q = h.position;
                q.y = if d == 0. {
                    q.y - 1e-13
                } else if d == 6. {
                    -4.
                } else {
                    q.y - d * (q.y + 4.) / 6.
                };
                let target = reference.sample(q, t).unwrap();
                compare(target, sea.sample(q, t).unwrap());
                compare(target, volume.sample(q, t).unwrap());
            }
        }
    }
}
#[test]
fn cascades_wet_boundaries_batch_and_time() {
    let e = Environment {
        depth: 12.,
        level: -1.,
        current: DVec2::new(-0.3, 0.6),
        ..Default::default()
    };
    let sea = Spectral::new(
        e,
        &[
            Band::default(),
            Band {
                seed: 47,
                hs: 0.4,
                toward: -DVec2::X,
                length: 256.,
                ..Default::default()
            },
        ],
    )
    .unwrap();
    let depths = [0., 1., 3., 12.];
    let frame = sea.volume_frame(1., &depths).unwrap();
    let interval = sea.volume_interval(1., 1.04, &depths).unwrap();
    let h = frame.surface(DVec2::new(-4., 12.), 1.).unwrap().position;
    let bed = h.with_y(-13.);
    let q = h.lerp(bed, 0.25);
    let points = [h, bed, q, h + DVec3::Y, bed - DVec3::Y];
    let field: &dyn OceanField = &frame;
    let mut result = vec![];
    field.batch(&points, 1., &mut result).unwrap();
    assert_eq!(result[0].gauge_pa, Some(0.));
    assert_eq!(result[1].fluid_velocity.unwrap().y, 0.);
    assert_eq!(result[1].fluid_acceleration.unwrap().y, 0.);
    compare(result[2], sea.sample(q, 1.).unwrap());
    compare(result[2], interval.sample(q, 1.).unwrap());
    for s in &result[3..] {
        assert!(
            !s.wet
                && s.gauge_pa.is_none()
                && s.fluid_velocity.is_none()
                && s.fluid_acceleration.is_none()
                && s.wave_pressure_pa.is_none()
        )
    }
    assert!(matches!(frame.sample(q, 1.1), Err(Error::OutsideTime)));
    assert!(matches!(interval.sample(q, 1.05), Err(Error::OutsideTime)));
    let at = |t| {
        let xz = DVec2::new(q.x, q.z);
        let h = interval.surface(xz, t).unwrap();
        assert_eq!(interval.sample(h.position, t).unwrap().gauge_pa, Some(0.));
        interval
            .sample(h.position.lerp(bed, 0.25), t)
            .unwrap()
            .fluid_velocity
            .unwrap()
    };
    assert!(at(1.02).distance((at(1.) + at(1.04)) * 0.5) < 1e-12);
    let load = integrate(
        field,
        &[Patch {
            center: q,
            outward_area: DVec3::NEG_Y,
        }],
        DVec3::ZERO,
        1.,
    )
    .unwrap()
    .unwrap();
    assert_eq!(load.force.y, result[2].gauge_pa.unwrap());
}
#[test]
fn deep_water_and_doppler_derivative() {
    let env = Environment {
        depth: 5000.,
        current: DVec2::new(2., -1.),
        ..Default::default()
    };
    let sea = Spectral::prescribed(env, 32, 32., &modes()).unwrap();
    let q = DVec3::new(0.3, -1., 0.4);
    let s = sea.sample(q, 0.).unwrap();
    let h = s.surface.position.y;
    let depth = (h - q.y) * env.depth / (env.depth + h);
    let v = |t| {
        let p = DVec2::new(q.x, q.z) + env.current * t;
        let top = sea.surface(p, t).unwrap().position;
        sea.sample(top.lerp(top.with_y(-env.depth), depth / env.depth), t)
            .unwrap()
            .fluid_velocity
            .unwrap()
    };
    let fd = (v(1e-5) - v(-1e-5)) / 2e-5;
    assert!(fd.distance(s.fluid_acceleration.unwrap()) < 1e-9);
    let b = sea.sample(q.with_y(-5000.), 0.).unwrap();
    assert_eq!(b.fluid_velocity.unwrap(), DVec3::new(2., 0., -1.));
    assert_eq!(b.wave_pressure_pa, Some(0.));
}
#[test]
fn invalid_mesh_or_column_is_rejected() {
    let build = |waves: &[Wave]| Spectral::prescribed(Environment::default(), 32, 32., waves);
    assert!(build(&[]).is_err());
    let w = modes()[0];
    assert!(build(&[w, w]).is_err());
    for wavelength in [2., TAU] {
        assert!(build(&[Wave { wavelength, ..w }]).is_err());
    }
    let sea = build(&[w]).unwrap();
    for depths in [
        &[][..],
        &[1., 100.],
        &[0., 3.],
        &[0., 1., 1., 100.],
        &[0., f64::NAN, 100.],
    ] {
        assert!(sea.volume_frame(0., depths).is_err())
    }
    assert!(sea.volume_interval(2., 1., &[0., 100.]).is_err());
}

#[test]
fn vertical_and_temporal_interpolation_converge() {
    let e = Environment {
        depth: 4.,
        ..Default::default()
    };
    let sea = Spectral::prescribed(e, 16, 32., &modes()).unwrap();
    let point = DVec3::new(2., -0.76, 0.);
    let target = sea.sample(point, 0.5).unwrap().fluid_velocity.unwrap();
    let rms = |n: usize| {
        let depths: Vec<_> = (0..=n).map(|j| e.depth * j as f64 / n as f64).collect();
        let layer = sea.volume_frame(0.5, &depths).unwrap();
        let err = (0..80)
            .map(|i| {
                let p = point.with_y(-0.4 - i as f64 * 0.04);
                sea.sample(p, 0.5)
                    .unwrap()
                    .fluid_velocity
                    .unwrap()
                    .distance_squared(layer.sample(p, 0.5).unwrap().fluid_velocity.unwrap())
            })
            .sum::<f64>();
        (err / 80.).sqrt()
    };
    let temporal = |h: f64| {
        let y = sea.surface(DVec2::new(2., 0.), 0.5).unwrap().position.y;
        let d = e.depth * (y - point.y) / (y + e.depth);
        sea.volume_interval(0.5 - h, 0.5 + h, &[0., d, e.depth])
            .unwrap()
            .sample(point, 0.5)
            .unwrap()
            .fluid_velocity
            .unwrap()
            .distance(target)
    };
    for errors in [[4, 8, 16].map(rms), [0.08, 0.04, 0.02].map(temporal)] {
        eprintln!("velocity errors m/s {errors:?}");
        for ab in errors.windows(2) {
            assert!(ab[1] < 0.35 * ab[0]);
        }
    }
}

#[test]
fn streaming_matches_independent_frames_without_accumulated_phase_error() {
    let sea = Spectral::new(
        Environment::default(),
        &[
            Band {
                n: 32,
                ..Default::default()
            },
            Band {
                n: 64,
                length: 256.,
                seed: 17,
                ..Default::default()
            },
        ],
    )
    .unwrap();
    let depths = [0., 1., 5., 100.];
    let mut stream = sea.volume_stream(0., 0.1, &depths).unwrap();
    let q = DVec3::new(-2.5, -3., 0.7);
    for t in [0.2, 1., 1234.] {
        let previous = stream.times()[1];
        let old = stream.interval().sample(q, previous).unwrap();
        stream.advance(t).unwrap();
        assert_eq!(stream.times(), [previous, t]);
        compare(old, stream.interval().sample(q, previous).unwrap());
        compare(
            sea.volume_frame(t, &depths).unwrap().sample(q, t).unwrap(),
            stream.interval().sample(q, t).unwrap(),
        );
        assert!(stream.advance(t).is_err());
        assert_eq!(stream.times(), [previous, t]);
    }
}
