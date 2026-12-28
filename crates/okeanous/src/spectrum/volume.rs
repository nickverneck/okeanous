//! Linear finite-depth wave kinematics, using the same amplitudes and phases as the FFT.
use super::*;
use std::f64::consts::FRAC_PI_2;

impl Spectral {
    /// Prescribe periodic, zero-chop sinusoidal components for wave tanks.
    /// Wave phases follow the sine convention of Analytical. Each nonzero
    /// wavevector must occupy a distinct FFT bin strictly below Nyquist.
    /// The band describes the dominant mode and combined modal variance.
    pub fn prescribed(
        env: Environment,
        n: usize,
        length: f64,
        waves: &[Wave],
    ) -> Result<Self, Error> {
        if !(8..=1024).contains(&n)
            || !n.is_power_of_two()
            || !length.is_finite()
            || length <= 0.
            || waves.iter().any(|w| w.chop != 0. || w.amplitude <= 0.)
        {
            return Err(Error::Invalid);
        }
        let analytical = Analytical::new(env, waves)?;
        let mut bins = Vec::with_capacity(waves.len());
        let mut occupied = std::collections::HashSet::new();
        let mut energy = 0.;
        for m in analytical.modes() {
            let ij = m.direction * (m.k * length / TAU);
            let integer = ij.round();
            if !ij.is_finite()
                || (ij - integer).length() > 1e-9
                || integer.length() >= n as f64 / 2.
                || integer == DVec2::ZERO
            {
                return Err(Error::Invalid);
            }
            let [x, z] = integer
                .rem_euclid(DVec2::splat(n as f64))
                .as_usizevec2()
                .to_array();
            let index = z * n + x;
            if !occupied.insert(index) {
                return Err(Error::Invalid);
            }
            let wavevector = integer * (TAU / length);
            let variance = m.amplitude.powi(2) / 2.;
            energy += variance;
            bins.push(Bin {
                wavevector,
                omega: env.dispersion(wavevector.length()).0 + wavevector.dot(env.current),
                variance,
                phase: m.phase - FRAC_PI_2,
                index,
            });
        }
        let peak = bins
            .iter()
            .max_by(|a, b| a.variance.total_cmp(&b.variance))
            .ok_or(Error::Invalid)?;
        if !energy.is_finite() || energy <= 0. {
            return Err(Error::Invalid);
        }
        let band = Band {
            n,
            length,
            hs: 4. * energy.sqrt(),
            period: TAU / env.dispersion(peak.wavevector.length()).0,
            toward: peak.wavevector.normalize(),
            gamma: 1.,
            seed: 0,
        };
        Ok(Self {
            env,
            plans: vec![Plan {
                band,
                bins,
                fft: FftPlanner::new().plan_fft_inverse(n),
            }],
        })
    }
}

fn capabilities(motion: bool) -> Capabilities {
    Capabilities {
        surface_motion: motion,
        hydrostatic: false,
        fluid_velocity: true,
        fluid_acceleration: true,
        wave_pressure: true,
    }
}

// Orbital velocity, linear material acceleration, pressure head, all in SI.
type Values = [f64; 7];

/// Positive distance down in the stretched column. Use expm1 in shallow water
/// and only nonpositive exponents at large kh.
fn transfers(k: f64, h: f64, d: f64) -> [f64; 3] {
    let a = (-k * d).exp();
    let b = (-k * (2. * h - d)).exp();
    let denom = -(-2. * k * h).exp_m1();
    [
        (a + b) / denom,
        a * (-(-2. * k * (h - d)).exp_m1()) / denom,
        (a + b) / (1. + (-2. * k * h).exp()),
    ]
}

fn water_sample(
    e: Environment,
    p: DVec3,
    surface: Surface,
    values: impl FnOnce(f64) -> Values,
) -> Result<Sample, Error> {
    let bed = e.level - e.depth;
    let column = surface.position.y - bed;
    if column <= 0. || !column.is_finite() {
        return Err(Error::Invalid);
    }
    let wet = p.y >= bed && p.y <= surface.position.y;
    let mut sample = Sample {
        surface,
        wet,
        gauge_pa: None,
        wave_pressure_pa: None,
        fluid_velocity: None,
        fluid_acceleration: None,
    };
    if wet {
        let depth = e.depth * ((surface.position.y - p.y) / column).clamp(0., 1.);
        let [vx, vy, vz, ax, ay, az, head] = values(depth);
        // Preserve the impermeable boundary exactly after FFT roundoff.
        let (vy, ay) = if p.y == bed { (0., 0.) } else { (vy, ay) };
        let head = if p.y == surface.position.y {
            p.y - e.level
        } else {
            head
        };
        sample.gauge_pa = Some(e.density * e.gravity * (e.level - p.y + head));
        sample.wave_pressure_pa = Some(e.density * e.gravity * head);
        sample.fluid_velocity = Some(horizontal(e.current) + DVec3::new(vx, vy, vz));
        sample.fluid_acceleration = Some(DVec3::new(ax, ay, az));
    }
    Ok(sample)
}

/// Direct f64 reference for sparse probes. Work scales with the number of modes.
/// Use volume_frame for many queries at the same simulation time.
impl OceanField for Spectral {
    fn environment(&self) -> Environment {
        self.env
    }
    fn capabilities(&self) -> Capabilities {
        capabilities(true)
    }
    fn surface(&self, p: DVec2, t: f64) -> Result<Surface, Error> {
        if !p.is_finite() || !t.is_finite() {
            return Err(Error::Invalid);
        }
        let mut y = 0.;
        let mut slope = DVec2::ZERO;
        let mut v = 0.;
        let mut a = 0.;
        for b in self.bins() {
            let w = self.env.dispersion(b.wavevector.length()).0;
            let (sin, cos) = (b.wavevector.dot(p) + b.phase - b.omega * t).sin_cos();
            let amp = (2. * b.variance).sqrt();
            y += amp * cos;
            slope -= b.wavevector * (amp * sin);
            v += amp * w * sin;
            a -= amp * w * w * cos;
        }
        Ok(Surface {
            position: DVec3::new(p.x, self.env.level + y, p.y),
            normal: DVec3::new(-slope.x, 1., -slope.y).normalize(),
            velocity: Some(horizontal(self.env.current) + DVec3::Y * v),
            acceleration: Some(DVec3::Y * a),
        })
    }
    fn sample(&self, p: DVec3, t: f64) -> Result<Sample, Error> {
        if !p.is_finite() {
            return Err(Error::Invalid);
        }
        let xz = DVec2::new(p.x, p.z);
        water_sample(self.env, p, self.surface(xz, t)?, |depth| {
            let mut v = DVec3::ZERO;
            let mut a = DVec3::ZERO;
            let mut head = 0.;
            for b in self.bins() {
                let k = b.wavevector.length();
                let d = horizontal(b.wavevector / k);
                let w = self.env.dispersion(k).0;
                let (sin, cos) = (b.wavevector.dot(xz) + b.phase - b.omega * t).sin_cos();
                let amp = (2. * b.variance).sqrt();
                let [u, y, r] = transfers(k, self.env.depth, depth);
                v += amp * w * (d * u * cos + DVec3::Y * y * sin);
                a += amp * w * w * (d * u * sin - DVec3::Y * y * cos);
                head += amp * r * cos;
            }
            [v.x, v.y, v.z, a.x, a.y, a.z, head]
        })
    }
}

/// Cached periodic water column. All layer coordinates are distances below
/// the mean level in the Wheeler-stretched frame. The surface matches Frame.
pub struct VolumeFrame {
    surface: Frame,
    depths: Vec<f64>,
    // Each cascade contains one flat row-major grid per depth.
    fields: Vec<Vec<Values>>,
}

/// Two time samples of a column, interpolated in stretched coordinates.
pub struct VolumeInterval {
    a: VolumeFrame,
    b: VolumeFrame,
}

impl Spectral {
    /// Precompute seven scalar fields per depth, per cascade. Depths in metres
    /// must begin at zero, end at the bed, and increase strictly.
    pub fn volume_frame(&self, t: f64, depths: &[f64]) -> Result<VolumeFrame, Error> {
        if depths.first() != Some(&0.)
            || depths.last() != Some(&self.env.depth)
            || depths.windows(2).any(|p| !p[1].is_finite() || p[1] <= p[0])
        {
            return Err(Error::Invalid);
        }
        let surface = self.frame(t)?;
        let mut fields = Vec::new();
        for plan in &self.plans {
            fields.push(plan.column(self.env, t, depths)?);
        }
        Ok(VolumeFrame {
            surface,
            depths: depths.to_vec(),
            fields,
        })
    }
    /// No extrapolation. Time step should resolve the fastest Doppler-shifted mode.
    pub fn volume_interval(
        &self,
        start: f64,
        end: f64,
        depths: &[f64],
    ) -> Result<VolumeInterval, Error> {
        if !end.is_finite() || end <= start {
            return Err(Error::Invalid);
        }
        Ok(VolumeInterval {
            a: self.volume_frame(start, depths)?,
            b: self.volume_frame(end, depths)?,
        })
    }
}

impl Plan {
    fn column(&self, env: Environment, t: f64, depths: &[f64]) -> Result<Vec<Values>, Error> {
        let n = self.band.n;
        let count = n * n;
        let mut out = Vec::new();
        out.try_reserve_exact(count.checked_mul(depths.len()).ok_or(Error::Invalid)?)
            .map_err(|_| Error::Invalid)?;
        let mut scratch = vec![Complex64::default(); self.fft.get_inplace_scratch_len()];
        let mut grids = [(); 4].map(|_| vec![Complex64::default(); count]);
        let modes: Vec<_> = self
            .bins
            .iter()
            .map(|b| {
                let i = b.index;
                let opposite = ((n - i / n) % n) * n + (n - i % n) % n;
                let k = b.wavevector.length();
                let omega = env.dispersion(k).0;
                let h =
                    Complex64::from_polar(0.5 * (2. * b.variance).sqrt(), b.phase - b.omega * t);
                (i, opposite, k, b.wavevector / k, omega, h)
            })
            .collect();
        for &depth in depths {
            for grid in &mut grids {
                grid.fill(Complex64::default());
            }
            for &(i, j, k, d, w, h) in &modes {
                let [u, y, r] = transfers(k, env.depth, depth);
                let phase = Complex64::new(h.im, -h.re);
                let vx = h * (w * u * d.x);
                let vz = h * (w * u * d.y);
                let vy = phase * (w * y);
                let ax = phase * (w * w * u * d.x);
                let az = phase * (w * w * u * d.y);
                let ay = h * (-w * w * y);
                // Pack two real spatial fields per complex inverse. Mirror
                // each independently to allow counter-propagating modes.
                let pairs = [(vx, vy), (vz, ax), (ay, az), (h * r, Complex64::default())];
                for (grid, (a, b)) in grids.iter_mut().zip(pairs) {
                    grid[i] += Complex64::new(a.re - b.im, a.im + b.re);
                    grid[j] += Complex64::new(a.re + b.im, -a.im + b.re);
                }
            }
            for grid in &mut grids {
                self.inverse_complex(grid, &mut scratch);
            }
            out.extend((0..count).map(|i| {
                let [a, b, c, d] = grids.each_ref().map(|g| g[i]);
                [a.re, a.im, b.re, b.im, c.re, c.im, d.re]
            }));
        }
        Ok(out)
    }
}

fn lerp(a: Values, b: Values, f: f64) -> Values {
    std::array::from_fn(|i| a[i] + f * (b[i] - a[i]))
}
impl VolumeFrame {
    fn values(&self, xz: DVec2, d: f64) -> Values {
        let high = self.depths.partition_point(|&z| z < d).max(1);
        let low = high - 1;
        let f = (d - self.depths[low]) / (self.depths[high] - self.depths[low]);
        let mut sum = [0.; 7];
        for (tile, field) in self.surface.tiles.iter().zip(&self.fields) {
            let n = tile.band.n;
            let q = (xz * (n as f64 / tile.band.length)).rem_euclid(DVec2::splat(n as f64));
            let (x, z) = (q.x as usize, q.y as usize);
            let at = |i: usize, j: usize, layer: usize| field[layer * n * n + (j % n) * n + i % n];
            let plane = |l| {
                lerp(
                    lerp(at(x, z, l), at(x + 1, z, l), q.x.fract()),
                    lerp(at(x, z + 1, l), at(x + 1, z + 1, l), q.x.fract()),
                    q.y.fract(),
                )
            };
            let v = lerp(plane(low), plane(high), f);
            for (s, x) in sum.iter_mut().zip(v) {
                *s += x
            }
        }
        sum
    }
}
impl OceanField for VolumeFrame {
    fn environment(&self) -> Environment {
        self.surface.env
    }
    fn capabilities(&self) -> Capabilities {
        capabilities(false)
    }
    fn surface(&self, xz: DVec2, t: f64) -> Result<Surface, Error> {
        self.surface.surface(xz, t)
    }
    fn sample(&self, p: DVec3, t: f64) -> Result<Sample, Error> {
        if !p.is_finite() {
            return Err(Error::Invalid);
        }
        let xz = DVec2::new(p.x, p.z);
        water_sample(self.environment(), p, self.surface(xz, t)?, |d| {
            self.values(xz, d)
        })
    }
}
impl VolumeInterval {
    fn fraction(&self, t: f64) -> Result<f64, Error> {
        if !t.is_finite() {
            return Err(Error::Invalid);
        }
        if !(self.a.surface.t..=self.b.surface.t).contains(&t) {
            return Err(Error::OutsideTime);
        }
        Ok((t - self.a.surface.t) / (self.b.surface.t - self.a.surface.t))
    }
}
impl OceanField for VolumeInterval {
    fn environment(&self) -> Environment {
        self.a.environment()
    }
    fn capabilities(&self) -> Capabilities {
        capabilities(false)
    }
    fn surface(&self, p: DVec2, t: f64) -> Result<Surface, Error> {
        if !p.is_finite() {
            return Err(Error::Invalid);
        }
        let f = self.fraction(t)?;
        let a = &self.a.surface;
        Ok(a.at(p, a.values(p).lerp(self.b.surface.values(p), f)))
    }
    fn sample(&self, p: DVec3, t: f64) -> Result<Sample, Error> {
        if !p.is_finite() {
            return Err(Error::Invalid);
        }
        let xz = DVec2::new(p.x, p.z);
        let f = self.fraction(t)?;
        water_sample(self.environment(), p, self.surface(xz, t)?, |d| {
            lerp(self.a.values(xz, d), self.b.values(xz, d), f)
        })
    }
}
