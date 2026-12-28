//! Deterministic volumetric benchmark, dataset and standing-tank probe comparison.
use okeanous::{spectrum::*, *};
use std::{
    f64::consts::{FRAC_PI_2, TAU},
    hint::black_box,
    io::{BufWriter, Write},
    time::Instant,
};

fn rms(values: [f64; 3], n: usize) -> [f64; 3] {
    values.map(|v| (v / n as f64).sqrt())
}

fn tank(path: &str) {
    let env = Environment {
        depth: 1.,
        ..Default::default()
    };
    let waves = [DVec2::X, -DVec2::X].map(|direction| Wave {
        direction,
        amplitude: 0.025,
        wavelength: 16.,
        phase: FRAC_PI_2,
        chop: 0.,
    });
    let sea = Spectral::prescribed(env, 8, 16., &waves).unwrap();
    let p = DVec3::new(2., -0.51, 0.);
    let file = std::fs::read_to_string(path).unwrap();
    let mut lines = file.lines();
    assert_eq!(
        lines.next(),
        Some("time_s,p_rgh_pa,u_east_m_s,u_up_m_s,u_south_m_s")
    );
    let mut n = 0;
    let mut errors = [[0.; 3]; 2];
    let mut end = 0.;
    let mut max_delta = [0.0_f64; 3];
    let layers: Vec<_> = (0..=16).map(|i| i as f64 / 16.).collect();
    for row in lines {
        let cols: Vec<f64> = row.split(',').map(|v| v.parse().unwrap()).collect();
        assert!(cols.len() == 5 && cols.iter().all(|x| x.is_finite()) && cols[0] > end);
        let t = cols[0];
        end = t;
        let frame = sea.volume_frame(t, &layers).unwrap();
        let measure = |s: Sample| {
            let v = s.fluid_velocity.unwrap();
            [s.wave_pressure_pa.unwrap(), v.x, v.y]
        };
        let direct = measure(sea.sample(p, t).unwrap());
        let fft = measure(frame.sample(p, t).unwrap());
        for j in 0..3 {
            errors[0][j] += (direct[j] - cols[j + 1]).powi(2);
            errors[1][j] += (fft[j] - cols[j + 1]).powi(2);
            max_delta[j] = max_delta[j].max((direct[j] - fft[j]).abs());
        }
        n += 1;
    }
    assert!((end * env.dispersion(TAU / 16.).0 - TAU).abs() < 1e-8);
    println!("probes,method,pressure_rms_pa,east_rms_m_s,up_rms_m_s");
    for (method, row) in ["direct", "fft"].into_iter().zip(errors) {
        let [p, u, w] = rms(row, n);
        println!("{n},{method},{p:.9},{u:.9},{w:.9}");
    }
    eprintln!("max FFT vs direct [Pa, m/s, m/s] {max_delta:?}");
}

fn benchmark(name: &str, mut f: impl FnMut(usize)) {
    let mut elapsed = vec![];
    for i in 0..110 {
        let t = Instant::now();
        f(i);
        if i >= 10 {
            elapsed.push(t.elapsed().as_secs_f64() * 1e6);
        }
    }
    elapsed.sort_by(f64::total_cmp);
    println!(
        "{name}: median {:.3} p95 {:.3} p99 {:.3} us",
        elapsed[49], elapsed[94], elapsed[98]
    );
}
fn main() {
    let mut args = std::env::args().skip(1);
    let action = args.next().unwrap_or_default();
    if action == "tank" {
        return tank(&args.next().expect("gauge.csv path"));
    }
    let env = Environment {
        depth: 24.,
        current: DVec2::new(0.35, -0.1),
        ..Default::default()
    };
    let sea = Spectral::new(
        env,
        &[
            Band::default(),
            Band {
                hs: 0.65,
                period: 8.,
                length: 256.,
                toward: DVec2::X,
                seed: 43,
                ..Default::default()
            },
        ],
    )
    .unwrap();
    let depths = [0., 0.25, 0.5, 1., 2., 4., 8., 16., 24.];
    let points: Vec<_> = (0..4096)
        .map(|i| {
            DVec3::new(
                (i % 64) as f64 - 32.,
                -1. - (i % 19) as f64,
                (i / 64) as f64 - 32.,
            )
        })
        .collect();
    if action == "csv" {
        let mut out = BufWriter::new(std::io::stdout().lock());
        writeln!(out,"time_s,x_m,y_m,z_m,surface_m,vx_m_s,vy_m_s,vz_m_s,ax_m_s2,ay_m_s2,az_m_s2,gauge_pa,wave_pa").unwrap();
        for step in 0..8 {
            let t = step as f64 / 8.;
            let field = sea.volume_frame(t, &depths).unwrap();
            for i in -64..=64 {
                let x = i as f64 * 0.5;
                let eta = field.surface(DVec2::new(x, 0.), t).unwrap().position.y;
                for j in 0..=48 {
                    let y = if j == 48 {
                        -env.depth
                    } else {
                        eta - (env.depth + eta) * (j as f64 / 48.)
                    };
                    let s = field.sample(DVec3::new(x, y, 0.), t).unwrap();
                    let [vx, vy, vz] = s.fluid_velocity.unwrap().to_array();
                    let [ax, ay, az] = s.fluid_acceleration.unwrap().to_array();
                    writeln!(
                        out,
                        "{t},{x},{y},0,{eta},{vx},{vy},{vz},{ax},{ay},{az},{},{}",
                        s.gauge_pa.unwrap(),
                        s.wave_pressure_pa.unwrap()
                    )
                    .unwrap();
                }
            }
        }
        return out.flush().unwrap();
    }
    assert!(action.is_empty() || action == "bench");
    let frame = sea.volume_frame(1., &depths).unwrap();
    let mut out = Vec::with_capacity(points.len());
    println!("two 64x64 cascades, 9 layers, {} bins", sea.bins().count());
    benchmark("direct single point", |i| {
        black_box(sea.sample(points[i], 1.).unwrap());
    });
    benchmark("cached batch 4096", |_| {
        frame.batch(black_box(&points), 1., &mut out).unwrap();
        black_box(&out);
    });
    benchmark("build volume", |i| {
        black_box(sea.volume_frame(i as f64 / 30., &depths).unwrap());
    });
    let mut stream = sea.volume_stream(0., 1. / 30., &depths).unwrap();
    benchmark("rolling update", |i| {
        stream.advance((i + 2) as f64 / 30.).unwrap();
        black_box(stream.interval());
    });
}
