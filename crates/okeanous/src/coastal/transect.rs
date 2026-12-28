//! Slowly varying parallel depth contours. X increases toward the shore.
use super::*;

/// Station of a regular wave propagating across parallel depth contours.
#[derive(Debug, Clone, Copy)]
pub struct RayPoint {
    pub x: f64,
    pub depth: f64,
    /// Crest-to-trough height in metres after dissipation.
    pub height: f64,
    /// (cross-shore, alongshore) in rad/m.
    pub k: DVec2,
    pub phase: f64,
    /// Shore-normal power per unit crest projection, W/m.
    pub power: f64,
    /// Power removed since the preceding station, W/m.
    pub dissipated: f64,
}
/// Stationary, unidirectional propagation. No currents or reflected waves.
/// The field is limited to the X interval spanned by the depth profile.
pub struct Transect {
    env: Environment,
    omega: f64,
    stations: Vec<RayPoint>,
}
impl Transect {
    /// Supply (x, positive depth) from offshore to shore, incident height (m),
    /// period (s), incidence from +X (radians) and a depth-limited H/h threshold.
    pub fn new(
        mut env: Environment,
        profile: &[(f64, f64)],
        height: f64,
        period: f64,
        angle: f64,
        breaker: f64,
    ) -> Result<Self, Error> {
        env.validate()?;
        if profile.len() < 2
            || env.current != DVec2::ZERO
            || ![height, period, breaker]
                .iter()
                .all(|&v| v.is_finite() && v > 0.)
            || breaker > 1.
            || !angle.is_finite()
            || angle.abs() >= TAU / 4.
        {
            return Err(Error::Invalid);
        }
        let omega = TAU / period;
        let mut stations: Vec<RayPoint> = Vec::with_capacity(profile.len());
        let mut along = 0.;
        for &(x, depth) in profile {
            if !x.is_finite() || !depth.is_finite() || depth <= 0. {
                return Err(Error::Invalid);
            }
            env.depth = depth;
            // Bracket the finite-depth root above both limiting wavenumbers.
            let mut lo = 0.;
            let mut hi =
                2. * (omega * omega / env.gravity).max(omega / (env.gravity * depth).sqrt());
            for _ in 0..64 {
                let mid = 0.5 * (hi + lo);
                if env.dispersion(mid).0 < omega {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            if stations.is_empty() {
                along = hi * angle.sin();
            }
            let cross = (hi * hi - along * along).sqrt();
            let cg_x = env.dispersion(hi).1 * cross / hi;
            if !cg_x.is_finite() || cg_x <= 0. {
                return Err(Error::Invalid);
            }
            let scale = env.density * env.gravity / 8. * cg_x;
            let (incoming, phase) = if let Some(last) = stations.last() {
                if x <= last.x {
                    return Err(Error::Invalid);
                }
                (
                    last.power,
                    last.phase + 0.5 * (x - last.x) * (last.k.x + cross),
                )
            } else {
                (scale * height * height, 0.)
            };
            let power = incoming.min(scale * (breaker * depth).powi(2));
            if !power.is_finite() || !phase.is_finite() {
                return Err(Error::Invalid);
            }
            stations.push(RayPoint {
                x,
                depth,
                height: (power / scale).sqrt(),
                k: DVec2::new(cross, along),
                phase,
                power,
                dissipated: incoming - power,
            });
        }
        env.depth = profile[0].1;
        Ok(Self {
            env,
            omega,
            stations,
        })
    }
    pub fn stations(&self) -> &[RayPoint] {
        &self.stations
    }
    fn evaluate(&self, p: DVec2, t: f64) -> Result<(Surface, f64), Error> {
        let s = &self.stations;
        if !p.is_finite() || !t.is_finite() || p.x < s[0].x || p.x > s.last().unwrap().x {
            return Err(Error::Invalid);
        }
        let i = s.partition_point(|r| r.x < p.x).max(1);
        let (a, b) = (s[i - 1], s[i]);
        let dx = b.x - a.x;
        let f = (p.x - a.x) / dx;
        let k = a.k.lerp(b.k, f);
        let phase = a.phase + 0.5 * (p.x - a.x) * (a.k.x + k.x) + k.y * p.y - self.omega * t;
        let (sin, cos) = phase.sin_cos();
        let amp = 0.5 * (a.height + f * (b.height - a.height));
        let slope = 0.5 * (b.height - a.height) / dx;
        let surface = Surface {
            position: DVec3::new(p.x, self.env.level + amp * sin, p.y),
            normal: DVec3::new(-slope * sin - amp * k.x * cos, 1., -amp * k.y * cos).normalize(),
            velocity: Some(-DVec3::Y * (self.omega * amp * cos)),
            acceleration: Some(-DVec3::Y * (self.omega.powi(2) * amp * sin)),
        };
        Ok((surface, a.depth + f * (b.depth - a.depth)))
    }
}
impl OceanField for Transect {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            surface_motion: true,
            hydrostatic: false,
            fluid_velocity: false,
            fluid_acceleration: false,
            wave_pressure: false,
        }
    }
    fn environment(&self) -> Environment {
        self.env
    }
    fn surface(&self, p: DVec2, t: f64) -> Result<Surface, Error> {
        Ok(self.evaluate(p, t)?.0)
    }
    fn sample(&self, p: DVec3, t: f64) -> Result<Sample, Error> {
        if !p.is_finite() {
            return Err(Error::Invalid);
        }
        let (surface, depth) = self.evaluate(DVec2::new(p.x, p.z), t)?;
        Ok(Sample {
            fluid_acceleration: None,
            wave_pressure_pa: None,
            surface,
            wet: p.y >= self.env.level - depth && p.y <= surface.position.y,
            fluid_velocity: None,
            gauge_pa: None,
        })
    }
}
