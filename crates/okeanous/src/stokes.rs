//! Second-order Stokes expansion for one regular, progressive wave.
use super::*;

/// A weakly nonlinear wave over a horizontal bed with uniform current.
/// The second harmonic is bound to the primary's phase speed. The velocity
/// potential is evaluated at physical height without vertical stretching.
#[derive(Clone, Debug)]
pub struct Stokes2 {
    env: Environment,
    mode: Mode,
    second: f64,
    first_speed: f64,
    second_speed: f64,
}

impl Stokes2 {
    /// Uses the sine phase of [Wave]. Rejects chop, zero amplitude, ka > 0.2
    /// or a second harmonic larger than 20% of the fundamental.
    pub fn new(env: Environment, wave: Wave) -> Result<Self, Error> {
        if wave.chop != 0. || wave.amplitude <= 0. {
            return Err(Error::Invalid);
        }
        let m = Analytical::new(env, &[wave])?.modes()[0];
        let kh = m.k * env.depth;
        let s = kh.tanh();
        let ka = m.k * m.amplitude;
        let ratio = 0.25 * ka * (3. - s * s) / s.powi(3);
        if ka > 0.2 || !ratio.is_finite() || ratio > 0.2 {
            return Err(Error::Invalid);
        }
        let denom = -(-2. * kh).exp_m1();
        let first_speed = m.amplitude * m.omega / denom;
        let second_speed = 6. * ka * first_speed * (-2. * kh).exp() / denom.powi(3);
        if !first_speed.is_finite() || !second_speed.is_finite() {
            return Err(Error::Invalid);
        }
        Ok(Self {
            env,
            mode: m,
            second: m.amplitude * ratio,
            first_speed,
            second_speed,
        })
    }

    /// Elevation amplitude (m) of the phase-locked second harmonic.
    pub fn second_amplitude(&self) -> f64 {
        self.second
    }

    fn evaluate(&self, p: DVec2, t: f64) -> Result<(Surface, Phase), Error> {
        let m = self.mode;
        let theta = m.k * m.direction.dot(p - self.env.current * t) + m.phase
            - std::f64::consts::FRAC_PI_2
            - m.omega * t;
        if !theta.is_finite() {
            return Err(Error::Invalid);
        }
        let (s, c) = theta.sin_cos();
        let phase = Phase {
            s,
            c,
            s2: 2. * s * c,
            c2: c * c - s * s,
        };
        let eta = m.amplitude * c + self.second * phase.c2;
        let slope = -m.amplitude * s - 2. * self.second * phase.s2;
        let curvature = -m.amplitude * c - 4. * self.second * phase.c2;
        Ok((
            Surface {
                position: DVec3::new(p.x, self.env.level + eta, p.y),
                normal: (DVec3::Y - horizontal(m.direction) * (m.k * slope)).normalize(),
                velocity: Some(horizontal(self.env.current) - DVec3::Y * (slope * m.omega)),
                acceleration: Some(DVec3::Y * (curvature * m.omega.powi(2))),
            },
            phase,
        ))
    }

    // Scale by negative powers of exp(kh) so deep-water modes cannot overflow.
    fn orbit(&self, y: f64, phase: Phase) -> Orbit {
        let m = self.mode;
        let up = (m.k * y).exp();
        let down = (-m.k * (2. * self.env.depth + y)).exp();
        let a = self.first_speed * (up + down);
        let b = self.first_speed * (up - down);
        let c = self.second_speed * (up * up + down * down);
        let d = self.second_speed * (up * up - down * down);
        let Phase { s, c: cos, s2, c2 } = phase;
        let u = a * cos + c * c2;
        let w = b * s + d * s2;
        // Include self-advection of the first-order velocity, drop cubic terms.
        let ax = m.omega * (a * s + 2. * c * s2) + m.k * (b * b - a * a) * cos * s;
        let ay = -m.omega * (b * cos + 2. * d * c2) + m.k * a * b;
        Orbit {
            velocity: horizontal(m.direction) * u + DVec3::Y * w,
            acceleration: horizontal(m.direction) * ax + DVec3::Y * ay,
            bernoulli: m.omega / m.k * u - 0.5 * ((a * cos).powi(2) + (b * s).powi(2)),
        }
    }
}

#[derive(Clone, Copy)]
struct Phase {
    s: f64,
    c: f64,
    s2: f64,
    c2: f64,
}

struct Orbit {
    velocity: DVec3,
    acceleration: DVec3,
    bernoulli: f64,
}

impl OceanField for Stokes2 {
    fn environment(&self) -> Environment {
        self.env
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            surface_motion: true,
            hydrostatic: false,
            fluid_velocity: true,
            fluid_acceleration: true,
            wave_pressure: true,
        }
    }
    fn surface(&self, p: DVec2, t: f64) -> Result<Surface, Error> {
        Ok(self.evaluate(p, t)?.0)
    }
    fn sample(&self, p: DVec3, t: f64) -> Result<Sample, Error> {
        if !p.is_finite() {
            return Err(Error::Invalid);
        }
        let (surface, phase) = self.evaluate(DVec2::new(p.x, p.z), t)?;
        let e = self.env;
        let bed = e.level - e.depth;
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
            let y = if p.y == bed { -e.depth } else { p.y - e.level };
            let eta = surface.position.y - e.level;
            let orbit = self.orbit(y, phase);
            // Refer Bernoulli pressure to the actual surface, cancelling
            // the spatially constant term and residual higher-order offset.
            let dynamic = orbit.bernoulli - self.orbit(eta, phase).bernoulli;
            sample.gauge_pa = Some(e.density * (e.gravity * (surface.position.y - p.y) + dynamic));
            sample.wave_pressure_pa = Some(e.density * (e.gravity * eta + dynamic));
            sample.fluid_velocity = Some(horizontal(e.current) + orbit.velocity);
            sample.fluid_acceleration = Some(orbit.acceleration);
        }
        Ok(sample)
    }
}
