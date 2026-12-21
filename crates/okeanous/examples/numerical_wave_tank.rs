//! Standing-wave comparison. Optional argument is the matching interFoam comparison.csv.
use okeanous::{coastal::*, *};
use std::f64::consts::PI;
fn main() {
    let n = 320;
    let env = Environment {
        depth: 1.,
        ..Default::default()
    };
    let grid = Grid {
        origin: DVec2::ZERO,
        size: [n, 1],
        spacing: 8. / n as f64,
        edges: [Edge::Wall; 2],
    };
    let k = PI / 8.;
    let mut sea = Coastal::new(grid, env, |p| Column {
        bed: -1.,
        depth: 1. + 0.05 * (k * p.x).cos(),
        ..Default::default()
    })
    .unwrap();
    let omega = env.dispersion(k).0;
    let mut samples: Vec<_> = (0..=40)
        .map(|i| (2. * PI * i as f64 / (omega * 40.), String::new()))
        .collect();
    if let Some(file) = std::env::args().nth(1) {
        samples = std::fs::read_to_string(file)
            .unwrap()
            .lines()
            .skip(1)
            .map(|l| {
                let mut values = l.split(',');
                (
                    values.next().unwrap().parse().unwrap(),
                    values.next().unwrap().to_owned(),
                )
            })
            .collect();
    }
    println!("time_s,airy_m,long_wave_m,finite_volume_m,vof_m");
    for (t, vof) in samples {
        sea.advance(t - sea.seconds()).unwrap();
        let mode = sea
            .columns()
            .iter()
            .enumerate()
            .map(|(i, c)| c.elevation() * (k * grid.center(i, 0).x).cos())
            .sum::<f64>()
            * 2.
            / n as f64;
        println!(
            "{t},{},{},{mode},{vof}",
            0.05 * (omega * t).cos(),
            0.05 * (k * env.gravity.sqrt() * t).cos()
        );
    }
}
