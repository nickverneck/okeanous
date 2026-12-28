//! Two horizontal point masses carrying pressure loads in a periodic flume.
//! Both loads lift at 3 s. The disturbed water continues freely for 1.5 s.
use okeanous::{DVec2, Environment, coastal::*};
use std::io::{self, Write};
fn main() -> io::Result<()> {
    let grid = Grid {
        origin: DVec2::new(-24., -16.),
        size: [192, 128],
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
            bed: -1.,
            depth: 1.,
            ..Default::default()
        },
    )
    .unwrap();
    let mut loads = [
        MovingLoad {
            center: DVec2::new(-8., -3.),
            velocity: DVec2::new(5., 0.8),
            radius: 1.5,
            peak_pa: 600.,
        },
        MovingLoad {
            center: DVec2::new(7., 3.),
            velocity: DVec2::new(-4., -0.6),
            radius: 1.75,
            peak_pa: 450.,
        },
    ];
    let mass = 240.;
    let momentum = |loads: &[MovingLoad]| loads.iter().map(|l| mass * l.velocity).sum::<DVec2>();
    let initial = momentum(&loads);
    let volume = sea.volume();
    let dt = 0.05;
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(out, "time_s,x_m,z_m,elevation_m,vx_m_s,vz_m_s")?;
    for tick in 1..=90 {
        if tick <= 60 {
            let exchange = sea.advance_loaded(dt, &loads).unwrap();
            for (load, impulse) in loads.iter_mut().zip(exchange.reactions) {
                load.center += load.velocity * dt;
                load.velocity += impulse / mass;
            }
        } else {
            sea.advance(dt).unwrap();
        }
        if tick == 60 || tick == 90 {
            let mut peak = 0.0_f64;
            for (i, c) in sea.columns().iter().enumerate() {
                let [x, z] = grid.center(i % grid.size[0], i / grid.size[0]).to_array();
                let [u, v] = c.velocity().to_array();
                peak = peak.max(c.elevation().abs());
                writeln!(
                    out,
                    "{:.2},{x},{z},{},{u},{v}",
                    sea.seconds(),
                    c.elevation()
                )?;
            }
            let dp = (sea.momentum() + momentum(&loads) - initial).length();
            let dv = (sea.volume() - volume).abs();
            eprintln!(
                "{:.2} s, peak |eta| {peak:.6} m, volume error {dv:.3e} m³, momentum error {dp:.3e} N s",
                sea.seconds()
            );
            assert!(dp < 1e-8 && dv < 1e-8 && peak > 0.001);
        }
    }
    out.flush()
}
