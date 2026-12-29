//! Normal incidence, one-cell-wide transect. Each row is one cell at a snapshot.
use okeanous::{coastal::*, spectrum::Spectral, *};
use std::io::{self, Write};
use std::time::Instant;

fn main() -> io::Result<()> {
    let env = Environment {
        depth: 1.,
        ..Default::default()
    };
    let waves = [
        Wave {
            direction: DVec2::X,
            wavelength: 24.,
            amplitude: 0.10,
            phase: 0.,
            chop: 0.,
        },
        Wave {
            direction: DVec2::X,
            wavelength: 48.,
            amplitude: 0.025,
            phase: 0.7,
            chop: 0.,
        },
    ];
    let offshore = Spectral::prescribed(env, 16, 48., &waves).unwrap();
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(
        out,
        "cells,mixing,time_s,x_m,bed_m,depth_m,velocity_m_s,viscosity_m2_s,dissipated_j_per_m"
    )?;
    for nx in [260, 520, 1040, 2080] {
        let dx = 52. / nx as f64;
        let grid = Grid {
            size: [nx, 1],
            origin: DVec2::ZERO,
            edges: [Edge::Wall; 2],
            spacing: dx,
        };
        for mixing in [false, true] {
            let mut sea = Coastal::new(grid, env, |p| {
                let bed = -1. + (p.x - 16.).max(0.) / 25.;
                Column {
                    bed,
                    depth: (-bed).max(0.),
                    ..Default::default()
                }
            })
            .unwrap();
            sea.connect_spectrum(&offshore, 8., Outlet::Wall).unwrap();
            if mixing {
                sea.set_breaking(Some(Breaking {
                    filter_s: 0.12,
                    onset: 0.3,
                    release: 0.1,
                    ..Default::default()
                }))
                .unwrap();
            }
            let volume = sea.volume();
            let mut peak_x = 0_f64;
            let mut elapsed = std::time::Duration::ZERO;
            let mut steps = 0;
            for _ in 1..=400 {
                let now = Instant::now();
                steps += sea.advance(0.1).unwrap();
                elapsed += now.elapsed();
                let runup = sea
                    .columns()
                    .iter()
                    .rposition(|c| c.depth >= 0.001)
                    .unwrap();
                peak_x = peak_x.max(grid.center(runup, 0).x);
                if nx == 520 {
                    let loss = sea.breaker_report().unwrap_or_default().dissipated_j / dx;
                    for (i, c) in sea.columns().iter().enumerate() {
                        let x = grid.center(i, 0).x;
                        let nu = sea.eddy_viscosity().map_or(0., |v| v[i]);
                        writeln!(
                            out,
                            "{nx},{},{:.1},{x:.2},{:.6},{:.9},{:.9},{nu:.9},{loss:.9}",
                            u8::from(mixing),
                            sea.seconds(),
                            c.bed,
                            c.depth,
                            c.velocity().x
                        )?;
                    }
                }
            }
            let report = sea.breaker_report().unwrap_or_default();
            let residual = sea.volume()
                - volume
                - sea.boundary_budget().unwrap().volume_m3.iter().sum::<f64>();
            let total_loss = (sea.boundary_budget().unwrap().energy_j.iter().sum::<f64>()
                - sea.mechanical_energy_j())
                / dx;
            eprintln!(
                "dx {dx:.3} m mixing {mixing} peak shore x {peak_x:.3} m, activations {}, mixing loss {:.5} J/m, total loss {total_loss:.3} J/m, volume error {residual:.3e} m³, {steps} steps in {elapsed:.2?}",
                report.activations,
                report.dissipated_j / dx
            );
            assert!(residual.abs() < 1e-9 && peak_x > 41. && peak_x < 51.9);
        }
    }
    Ok(())
}
