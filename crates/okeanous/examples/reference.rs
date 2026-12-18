//! Reproduce a seeded wave field as CSV, or time the two reference samplers.
use okeanous::{spectrum::*, *};
use std::{
    hint::black_box,
    io::{self, Write},
    time::Instant,
};

fn time(name: &str, n: usize, mut work: impl FnMut(usize)) {
    let mut timings = Vec::new();
    for i in 0..110 {
        let start = Instant::now();
        for j in 0..n {
            work(i * n + j);
        }
        if i >= 10 {
            timings.push(start.elapsed().as_secs_f64() * 1e6 / n as f64);
        }
    }
    timings.sort_by(f64::total_cmp);
    println!(
        "{name} us/op (median p95 p99) {:.4} {:.4} {:.4}",
        timings[49], timings[94], timings[98]
    );
}
fn main() -> io::Result<()> {
    let env = Environment::default();
    let b = Band::default();
    let sea = Spectral::new(env, &[b]).unwrap();
    if std::env::args().nth(1).as_deref() == Some("csv") {
        let mut out = io::BufWriter::new(io::stdout().lock());
        writeln!(out, "time_s,x_m,z_m,elevation_m,nx,ny,nz")?;
        for i in 0..8 {
            let t = i as f64 / 8.;
            let frame = sea.frame(t).unwrap();
            for z in 0..b.n {
                for x in 0..b.n {
                    let p = DVec2::new(x as f64, z as f64) * (b.length / b.n as f64);
                    let s = frame.surface(p, t).unwrap();
                    let n = s.normal;
                    writeln!(
                        out,
                        "{t},{},{},{},{},{},{}",
                        p.x, p.y, s.position.y, n.x, n.y, n.z
                    )?;
                }
            }
        }
        return out.flush();
    }
    let modes: Vec<_> = (0..8)
        .map(|i| {
            let f = i as f64;
            Wave {
                direction: DVec2::from_angle(f),
                wavelength: 4. + f,
                amplitude: 0.1,
                phase: f,
                chop: 0.5,
            }
        })
        .collect();
    let waves = Analytical::new(env, &modes).unwrap();
    let point = |i| DVec2::new((i % 256) as f64 * 0.5, (i / 256 % 256) as f64 * 0.5);
    let frame = sea.frame(3.).unwrap();
    time("analytical 8-mode inverse", 1024, |i| {
        black_box(waves.surface(point(i), 3.).unwrap());
    });
    time("FFT snapshot bilinear", 4096, |i| {
        black_box(frame.surface(point(i), 3.).unwrap());
    });
    for n in [64, 128, 256] {
        let solver = Spectral::new(env, &[Band { n, ..b }]).unwrap();
        time(&format!("FFT frame {n}"), 1, |i| {
            black_box(solver.frame(i as f64 / 30.).unwrap());
        });
    }
    Ok(())
}
