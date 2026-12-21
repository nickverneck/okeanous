//! Optional 10 Hz Ocean Lab instrument feed. Use the actual displayed snapshot
//! when available and the same timestamp for every comparison.
use super::*;
use okeanous::interaction::Airy;
use std::f64::consts::TAU;

pub(super) fn publish(
    ocean: Res<Ocean>,
    snapshot: Option<Res<Snapshot>>,
    mut experiment: ResMut<Experiment>,
    mut last: Local<Option<f64>>,
    lab: Res<Lab>,
) {
    let t = snapshot.as_ref().map_or(ocean.seconds, |s| s.seconds);
    if last.is_some_and(|l| l == t || (!lab.paused && (t - l).abs() < 0.1)) {
        return;
    }
    let env = ocean.field.environment();
    let e = experiment.as_mut();
    if e.solver.is_none() {
        e.solver = Some(Spectral::with_shape(env, &e.bands[..e.count], e.shape).unwrap());
    }
    let solver = e.solver.as_ref().unwrap();
    let fallback: Box<dyn OceanField>;
    let fft: &dyn OceanField = if let Some(frame) = snapshot.as_ref() {
        frame.field.as_ref()
    } else {
        fallback = if e.chop > 0.
            && let Ok(f) = solver.choppy_frame(t, e.chop)
        {
            Box::new(f)
        } else {
            Box::new(solver.frame(t).unwrap())
        };
        fallback.as_ref()
    };
    let modes = ocean
        .field
        .modes()
        .iter()
        .map(|m| Wave {
            direction: m.direction,
            wavelength: TAU / m.k,
            amplitude: m.amplitude,
            chop: 0.,
            phase: m.phase,
        })
        .collect::<Vec<_>>();
    let airy = Airy::new(env, &modes).unwrap();
    let mut data = vec![
        t,
        env.density * env.gravity * solver.bins().map(|b| b.variance).sum::<f64>(),
    ];
    let mut energy = [0.; 80];
    for b in solver.bins() {
        let freq = (b.omega - b.wavevector.dot(env.current)) / TAU;
        if let Some(v) = energy.get_mut((freq * 100.) as usize) {
            *v += 100. * b.variance;
        }
    }
    data.extend(energy);
    for i in 0..=128 {
        let xz = DVec2::new(i as f64 * 0.5 - 32., -5.);
        let a = ocean.field.surface(xz, t).unwrap();
        let b = fft.surface(xz, t).unwrap();
        let p = okeanous::DVec3::new(xz.x, env.level - 2., xz.y);
        let s = airy.sample(p, t).unwrap();
        let u = s.fluid_velocity.unwrap_or(okeanous::DVec3::NAN);
        data.extend([
            xz.x,
            a.position.y - env.level,
            b.position.y - env.level,
            a.normal.x,
            a.normal.y,
            a.normal.z,
            u.x,
            u.y,
            u.z,
            s.gauge_pa.unwrap_or(f64::NAN),
        ]);
    }
    let _ = js_sys::Reflect::set(
        &js_sys::global(),
        &"oceanTrace".into(),
        &js_sys::Float64Array::from(data.as_slice()),
    );
    *last = Some(t);
}
