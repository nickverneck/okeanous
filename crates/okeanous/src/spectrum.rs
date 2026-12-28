//! Seeded directional JONSWAP. Each cascade is a periodic, linear, vertical
//! displacement field. Independent component heights combine in quadrature.
use super::*;
use rustfft::{Fft, FftPlanner, num_complex::Complex64};
use std::sync::Arc;
mod volume;
pub use volume::{VolumeFrame, VolumeInterval, VolumeStream};

/// Spectral shape. All variants normalize to the band's target variance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Jonswap,
    Tma,
    /// Phillips k-space law with one-sided cosine squared spreading.
    /// Wind speed sets L=U²/g. Peak period and gamma are ignored.
    Phillips {
        wind_m_s: f64,
    },
}
/// A single sea or swell system. Length and significant height in m, period in s.
#[derive(Clone, Copy, Debug)]
pub struct Band {
    pub n: usize,
    pub length: f64,
    pub hs: f64,
    pub period: f64,
    pub gamma: f64,
    pub toward: DVec2,
    pub seed: u64,
}
impl Default for Band {
    fn default() -> Self {
        Self {
            n: 64,
            length: 128.,
            hs: 1.,
            period: 5.,
            gamma: 3.3,
            toward: DVec2::Y,
            seed: 42,
        }
    }
}
impl Band {
    /// Fully developed Pierson–Moskowitz approximation from positive wind at 10 m.
    pub fn wind_sea(wind: DVec2, gravity: f64, seed: u64) -> Self {
        let u = wind.length();
        Self {
            toward: wind,
            hs: 0.22 * u * u / gravity,
            period: 7.7 * u / gravity,
            gamma: 1.,
            seed,
            ..Self::default()
        }
    }
}
/// Spectral power per discrete cell, after truncation and normalization.
#[derive(Clone, Copy, Debug)]
pub struct Bin {
    pub wavevector: DVec2,
    pub omega: f64,
    pub variance: f64,
    pub phase: f64,
    pub index: usize,
}
struct Plan {
    band: Band,
    bins: Vec<Bin>,
    fft: Arc<dyn Fft<f64>>,
}
/// Reusable inverse FFT plans and phase realizations.
pub struct Spectral {
    env: Environment,
    plans: Vec<Plan>,
}
fn phase(state: &mut u64) -> f64 {
    // SplitMix64, mapped to one full turn.
    *state = state.wrapping_add(0x9e3779b97f4a7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    ((z ^ (z >> 31)) >> 11) as f64 * (TAU / 9007199254740992.)
}
impl Spectral {
    pub fn new(env: Environment, bands: &[Band]) -> Result<Self, Error> {
        Self::with_shape(env, bands, Shape::Jonswap)
    }
    pub fn with_shape(env: Environment, bands: &[Band], shape: Shape) -> Result<Self, Error> {
        env.validate()?;
        if bands.is_empty() {
            return Err(Error::Invalid);
        }
        let mut planner = FftPlanner::new();
        let mut plans = vec![];
        for &band in bands {
            let Band {
                n,
                length,
                hs,
                period,
                gamma,
                toward,
                mut seed,
            } = band;
            if !n.is_power_of_two()
                || !(8..=1024).contains(&n)
                || ![length, hs, period, gamma]
                    .iter()
                    .all(|v| v.is_finite() && *v > 0.)
            {
                return Err(Error::Invalid);
            }
            let dir = toward.try_normalize().ok_or(Error::Invalid)?;
            let dk = TAU / length;
            let peak = TAU / period;
            let mut bins = vec![];
            let mut sum = 0.;
            let half = n as i32 / 2;
            if let Shape::Phillips { wind_m_s } = shape {
                if !wind_m_s.is_finite() || wind_m_s <= 0. {
                    return Err(Error::Invalid);
                }
            } else if peak < env.dispersion(dk).0 || peak > env.dispersion(dk * (half - 1) as f64).0
            {
                return Err(Error::Invalid);
            }
            for y in 1 - half..half {
                for x in 1 - half..half {
                    let wavevector = DVec2::new(x as f64, y as f64) * dk;
                    let k = wavevector.length();
                    if k == 0. || k >= dk * half as f64 {
                        continue;
                    }
                    let spread = (wavevector.dot(dir) / k).max(0.).powi(4);
                    if spread == 0. {
                        continue;
                    }
                    let (w, cg) = env.dispersion(k);
                    let sigma = if w <= peak { 0.07 } else { 0.09 };
                    let b = (-0.5 * ((w / peak - 1.) / sigma).powi(2)).exp();
                    let variance = w.powi(-5)
                        * (-1.25 * (peak / w).powi(4)).exp()
                        * gamma.powf(b)
                        * spread
                        * cg
                        / k
                        * dk
                        * dk;
                    let variance = match shape {
                        Shape::Jonswap => variance,
                        Shape::Tma => {
                            let kh = k * env.depth;
                            variance * kh.tanh().powi(2) / (1. + 2. * kh / (2. * kh).sinh())
                        }
                        Shape::Phillips { wind_m_s } => {
                            let l = wind_m_s.powi(2) / env.gravity;
                            (-1. / (k * l).powi(2)).exp() * spread.sqrt() * dk * dk / k.powi(4)
                        }
                    };
                    let index =
                        y.rem_euclid(n as i32) as usize * n + x.rem_euclid(n as i32) as usize;
                    sum += variance;
                    bins.push(Bin {
                        wavevector,
                        omega: w + wavevector.dot(env.current),
                        variance,
                        phase: phase(&mut seed),
                        index,
                    });
                }
            }
            if !sum.is_finite() || sum <= 0. {
                return Err(Error::Invalid);
            }
            for b in &mut bins {
                b.variance = b.variance / sum * (hs / 4.).powi(2);
            }
            plans.push(Plan {
                band,
                bins,
                fft: planner.plan_fft_inverse(n),
            });
        }
        Ok(Self { env, plans })
    }
    /// Cache two frames for linear time interpolation without repeating FFTs
    /// per query. Choose a step small relative to the shortest resolved period.
    pub fn interval(&self, start: f64, end: f64) -> Result<Interval, Error> {
        if end <= start {
            return Err(Error::Invalid);
        }
        Ok(Interval {
            a: self.frame(start)?,
            b: self.frame(end)?,
        })
    }
    /// Discrete bins for one independently normalized sea system, in FFT order.
    pub fn component(&self, index: usize) -> Option<(Band, &[Bin])> {
        self.plans.get(index).map(|p| (p.band, p.bins.as_slice()))
    }
    pub fn bins(&self) -> impl Iterator<Item = &Bin> {
        self.plans.iter().flat_map(|p| p.bins.iter())
    }
    /// Generate one shared frame, once per simulation tick.
    pub fn frame(&self, t: f64) -> Result<Frame, Error> {
        if !t.is_finite() {
            return Err(Error::Invalid);
        }
        let mut tiles = vec![];
        for p in &self.plans {
            let n = p.band.n;
            let mut data = vec![Complex64::default(); n * n];
            for b in &p.bins {
                data[b.index] =
                    Complex64::from_polar((2. * b.variance).sqrt(), b.phase - b.omega * t);
            }
            tiles.push(p.inverse(data));
        }
        Ok(Frame {
            t,
            env: self.env,
            tiles,
        })
    }
}
impl Plan {
    fn inverse_complex(&self, data: &mut [Complex64], scratch: &mut [Complex64]) {
        let n = self.band.n;
        for _ in 0..2 {
            self.fft.process_with_scratch(data, scratch);
            for i in 0..n {
                for j in 0..i {
                    data.swap(i * n + j, j * n + i);
                }
            }
        }
    }
    fn inverse(&self, mut data: Vec<Complex64>) -> Tile {
        let mut scratch = vec![Complex64::default(); self.fft.get_inplace_scratch_len()];
        self.inverse_complex(&mut data, &mut scratch);
        Tile {
            band: self.band,
            h: data.into_iter().map(|v| v.re).collect(),
        }
    }
}
struct Tile {
    band: Band,
    h: Vec<f64>,
}
impl Tile {
    fn interpolate(&self, xz: DVec2) -> DVec3 {
        let n = self.band.n;
        let scale = n as f64 / self.band.length;
        let u = (xz * scale).rem_euclid(DVec2::splat(n as f64));
        let (x, y) = (u.x.floor() as usize, u.y.floor() as usize);
        let value = |x: usize, y: usize| self.h[y % n * n + x % n];
        let (a, b, c, d) = (
            value(x, y),
            value(x + 1, y),
            value(x, y + 1),
            value(x + 1, y + 1),
        );
        let f = u.fract();
        let dx = (b - a) * (1. - f.y) + (d - c) * f.y;
        let dz = (c - a) * (1. - f.x) + (d - b) * f.x;
        DVec3::new(-scale * dx, a + (c - a) * f.y + dx * f.x, -scale * dz)
    }
}
/// Immutable snapshot. Samples at a different time explicitly fail.
pub struct Frame {
    t: f64,
    env: Environment,
    tiles: Vec<Tile>,
}
impl OceanField for Frame {
    fn environment(&self) -> Environment {
        self.env
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            surface_motion: false,
            hydrostatic: false,
            fluid_velocity: false,
            fluid_acceleration: false,
            wave_pressure: false,
        }
    }
    fn surface(&self, xz: DVec2, t: f64) -> Result<Surface, Error> {
        if !xz.is_finite() {
            return Err(Error::Invalid);
        }
        if t != self.t {
            return Err(Error::OutsideTime);
        }
        Ok(self.at(xz, self.values(xz)))
    }
}
impl Frame {
    fn values(&self, xz: DVec2) -> DVec3 {
        self.tiles.iter().map(|g| g.interpolate(xz)).sum()
    }
    fn at(&self, xz: DVec2, v: DVec3) -> Surface {
        Surface {
            position: DVec3::new(xz.x, v.y + self.env.level, xz.y),
            normal: DVec3::new(v.x, 1., v.z).normalize(),
            velocity: None,
            acceleration: None,
        }
    }
}
/// Linear time interpolation of elevation and unnormalized slopes. No extrapolation.
pub struct Interval {
    a: Frame,
    b: Frame,
}
impl OceanField for Interval {
    fn environment(&self) -> Environment {
        self.a.env
    }
    fn capabilities(&self) -> Capabilities {
        self.a.capabilities()
    }
    fn surface(&self, xz: DVec2, t: f64) -> Result<Surface, Error> {
        if !xz.is_finite() || !t.is_finite() {
            return Err(Error::Invalid);
        }
        if !(self.a.t..=self.b.t).contains(&t) {
            return Err(Error::OutsideTime);
        }
        let r = (t - self.a.t) / (self.b.t - self.a.t);
        Ok(self.a.at(xz, self.a.values(xz).lerp(self.b.values(xz), r)))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crossing_systems_and_time_interpolation() {
        let b = Band::default();
        let swell = Band {
            length: 256.,
            hs: 0.8,
            period: 8.,
            toward: DVec2::X,
            seed: 2,
            ..b
        };
        let build = |bands: &[Band]| Spectral::new(Environment::default(), bands).unwrap();
        let sea = build(&[b, swell]);
        let at =
            |field: &dyn OceanField, t| field.surface(DVec2::new(3.2, -9.7), t).unwrap().position.y;
        let h = |b| at(&build(&[b]).frame(0.).unwrap(), 0.);
        let interval = sea.interval(0., 0.02).unwrap();
        assert!((at(&interval, 0.) - h(b) - h(swell)).abs() < 1e-12);
        assert!(
            (at(&interval, 0.01) - 0.5 * (at(&interval, 0.) + at(&interval, 0.02))).abs() < 1e-12
        );
        assert_eq!(interval.surface(DVec2::ZERO, 0.03), Err(Error::OutsideTime));
    }
    #[test]
    fn fft_matches_direct_sum_and_energy() {
        let b = Band::default();
        let sea = Spectral::new(Environment::default(), &[b]).unwrap();
        assert!(sea.bins().all(|m| m.wavevector.dot(b.toward) > 0.));
        for t in [0., 17., 1234.] {
            let f = sea.frame(t).unwrap();
            let var = f.tiles[0].h.iter().map(|h| h * h).sum::<f64>() / (b.n * b.n) as f64;
            assert!((4. * var.sqrt() - b.hs).abs() < 1e-12);
            let p = DVec2::new(-4., 12.);
            let direct: f64 = sea
                .bins()
                .map(|m| {
                    (2. * m.variance).sqrt() * (m.wavevector.dot(p) - m.omega * t + m.phase).cos()
                })
                .sum();
            assert!((direct - f.surface(p, t).unwrap().position.y).abs() < 1e-11);
            assert_eq!(f.surface(p, t + 1.), Err(Error::OutsideTime));
            assert_eq!(f.tiles[0].h, sea.frame(t).unwrap().tiles[0].h);
        }
    }
}

/// Displaced periodic grid. The horizontal map is inverted before returning
/// a world-space sample. Strength is a dimensionless kinematic control.
pub struct ChoppyFrame {
    height: Frame,
    offsets: Vec<[Tile; 2]>,
}
impl Spectral {
    /// Reject frames whose displacement cannot be certified globally one-to-one.
    pub fn choppy_frame(&self, t: f64, strength: f64) -> Result<ChoppyFrame, Error> {
        if !strength.is_finite() || strength < 0. {
            return Err(Error::Invalid);
        }
        let height = self.frame(t)?;
        let mut offsets = Vec::new();
        let mut bound = 0.;
        for plan in &self.plans {
            let n = plan.band.n;
            let pair = [0, 1].map(|axis| {
                let mut data = vec![Complex64::default(); n * n];
                for b in &plan.bins {
                    let amp = strength * b.wavevector.normalize()[axis] * (2. * b.variance).sqrt();
                    data[b.index] = Complex64::from_polar(amp, b.phase - b.omega * t + TAU / 4.);
                }
                plan.inverse(data)
            });
            // Max norm of each bilinear partial occurs at one of its two edges.
            let mut maxima = DVec2::ZERO;
            for i in 0..n * n {
                let at = |i| DVec2::new(pair[0].h[i], pair[1].h[i]);
                let x = (i / n) * n + (i + 1) % n;
                let z = (i + n) % (n * n);
                maxima = maxima.max(DVec2::new(at(x).distance(at(i)), at(z).distance(at(i))));
            }
            bound += maxima.length() * n as f64 / plan.band.length;
            offsets.push(pair);
        }
        if bound >= 0.95 {
            return Err(Error::Folding);
        }
        Ok(ChoppyFrame { height, offsets })
    }
}
impl ChoppyFrame {
    fn map(&self, q: DVec2) -> (DVec2, glam::DMat2) {
        let mut offsets = [DVec3::ZERO; 2];
        for pair in &self.offsets {
            for (v, tile) in offsets.iter_mut().zip(pair) {
                *v += tile.interpolate(q);
            }
        }
        let [x, z] = offsets;
        (
            q + DVec2::new(x.y, z.y),
            glam::DMat2::from_cols_array(&[1. - x.x, -z.x, -x.z, 1. - z.z]),
        )
    }
    pub fn forward(&self, q: DVec2) -> Surface {
        let (p, j) = self.map(q);
        self.project(q, p, j)
    }
    fn project(&self, q: DVec2, p: DVec2, j: glam::DMat2) -> Surface {
        let h = self.height.values(q);
        let slope = j.inverse().transpose() * DVec2::new(h.x, h.z);
        self.height.at(p, DVec3::new(slope.x, h.y, slope.y))
    }
}
impl OceanField for ChoppyFrame {
    fn environment(&self) -> Environment {
        self.height.env
    }
    fn capabilities(&self) -> Capabilities {
        self.height.capabilities()
    }
    fn parametric_surface(&self, grid: DVec2, t: f64) -> Result<Surface, Error> {
        if !grid.is_finite() {
            return Err(Error::Invalid);
        }
        if t != self.height.t {
            return Err(Error::OutsideTime);
        }
        Ok(self.forward(grid))
    }
    fn surface(&self, p: DVec2, t: f64) -> Result<Surface, Error> {
        if !p.is_finite() {
            return Err(Error::Invalid);
        }
        if t != self.height.t {
            return Err(Error::OutsideTime);
        }
        let mut q = p;
        // Bilinear derivatives can jump across cell boundaries. If Newton
        // cycles, the certified contraction still supplies a convergent map.
        for step in 0..640 {
            if step == 16 {
                q = p;
            }
            let (x, j) = self.map(q);
            let residual = x - p;
            if residual.length_squared() < 1e-20 {
                return Ok(self.project(q, x, j));
            }
            q -= if step < 16 {
                j.inverse() * residual
            } else {
                residual
            };
        }
        Err(Error::NoConvergence)
    }
}
/// One interval [low, high) of measured, nondirectional variance density.
#[derive(Clone, Copy, Debug)]
pub struct Observation {
    pub low_hz: f64,
    pub high_hz: f64,
    pub density_m2_hz: f64,
}
impl Spectral {
    /// Redistribute observed band energy over resolved Fourier modes. Direction
    /// and cos⁴ spread are assumptions. Reject unresolved positive bands.
    /// Height and period are derived from the measurements.
    pub fn observed(
        env: Environment,
        n: usize,
        length: f64,
        toward: DVec2,
        seed: u64,
        obs: &[Observation],
    ) -> Result<Self, Error> {
        let mut m0 = 0.;
        let mut peak = 0.;
        let mut max_density = 0.;
        let mut last = 0.;
        for o in obs {
            if ![o.low_hz, o.high_hz, o.density_m2_hz]
                .iter()
                .all(|x| x.is_finite())
                || o.low_hz < last
                || o.high_hz <= o.low_hz
                || o.density_m2_hz < 0.
            {
                return Err(Error::Invalid);
            }
            last = o.high_hz;
            m0 += o.density_m2_hz * (o.high_hz - o.low_hz);
            if o.density_m2_hz > max_density {
                max_density = o.density_m2_hz;
                peak = (o.low_hz + o.high_hz) * 0.5;
            }
        }
        let band = Band {
            n,
            length,
            toward,
            seed,
            hs: 4. * m0.sqrt(),
            period: peak.recip(),
            gamma: 1.,
        };
        let mut model = Self::new(env, &[band])?;
        let mut weights = vec![0.; obs.len()];
        let bins = &mut model.plans[0].bins;
        let index = |k: f64| {
            let f = env.dispersion(k).0 / TAU;
            let j = obs.partition_point(|o| o.high_hz <= f);
            obs.get(j).filter(|o| o.low_hz <= f).map(|_| j)
        };
        let direction = toward.normalize();
        for b in bins.iter_mut() {
            let k = b.wavevector.length();
            b.variance = 0.;
            if let Some(j) = index(k) {
                let w = (b.wavevector.dot(direction) / k).max(0.).powi(4) * env.dispersion(k).1 / k;
                weights[j] += w;
                b.variance = w;
            }
        }
        for (o, w) in obs.iter().zip(&mut weights) {
            if o.density_m2_hz > 0. {
                if *w <= 0. {
                    return Err(Error::Invalid);
                }
                *w = o.density_m2_hz * (o.high_hz - o.low_hz) / *w;
            } else {
                *w = 0.;
            }
        }
        for b in bins.iter_mut() {
            if let Some(j) = index(b.wavevector.length()) {
                b.variance *= weights[j];
            }
        }
        bins.retain(|b| b.variance > 0.);
        Ok(model)
    }
}
