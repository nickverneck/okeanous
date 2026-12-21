//! Compare a moment-matched single sea to a measured nondirectional spectrum.
use okeanous::{
    Environment,
    spectrum::{Band, Observation, Spectral},
};
use std::f64::consts::TAU;

fn main() {
    let csv = include_str!("../../../validation/buoy/46042_20261221_0450.csv");
    let obs: Vec<[f64; 3]> = csv
        .lines()
        .skip(1)
        .map(|line| {
            let mut cols = line.split(',');
            std::array::from_fn(|_| cols.next().unwrap().parse().unwrap())
        })
        .collect();
    let m0 = obs.iter().map(|[_, df, s]| df * s).sum::<f64>();
    let peak = obs.iter().max_by(|a, b| a[2].total_cmp(&b[2])).unwrap()[0];
    let band = Band {
        n: 1024,
        length: 1536.,
        hs: 4. * m0.sqrt(),
        period: peak.recip(),
        ..Default::default()
    };
    let env = Environment {
        depth: 1000.,
        ..Default::default()
    };
    let model = Spectral::new(env, &[band]).unwrap();
    let mut variance = vec![0.; obs.len()];
    // The first 13 centres are published rounded to the nearest millihertz.
    let mut edges = vec![0.030];
    for [_, df, _] in &obs {
        edges.push(edges.last().unwrap() + df);
    }
    let measured: Vec<_> = obs
        .iter()
        .enumerate()
        .map(|(j, &[_, _, s])| Observation {
            low_hz: edges[j],
            high_hz: edges[j + 1],
            density_m2_hz: s,
        })
        .collect();
    let reconstruction =
        Spectral::observed(env, band.n, band.length, band.toward, band.seed, &measured).unwrap();
    let mut recovered = vec![0.; obs.len()];
    for b in reconstruction.bins() {
        let j = edges.partition_point(|&edge| edge <= b.omega / TAU);
        recovered[j - 1] += b.variance;
    }
    let mut omitted = 0.;
    for b in model.bins() {
        let hz = b.omega / TAU;
        let j = edges.partition_point(|&edge| edge <= hz);
        if j == 0 || j > obs.len() {
            omitted += b.variance;
        } else {
            variance[j - 1] += b.variance;
        }
    }
    let mut l1 = 0.;
    println!("frequency_hz,width_hz,measured_m2_hz,jonswap_m2_hz,reconstructed_m2_hz");
    for (([hz, df, s], model), actual) in obs.iter().zip(variance).zip(recovered) {
        assert!((actual - s * df).abs() < 1e-11);
        l1 += (model - s * df).abs();
        println!("{hz},{df},{s},{:.8},{:.8}", model / df, actual / df);
    }
    eprintln!(
        "Hm0 {:.4} m, peak {:.4} s, normalized in-band L1 {:.6}, outside {:.6}",
        band.hs,
        band.period,
        l1 / m0,
        omitted / m0
    );
}
