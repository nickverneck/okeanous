//! One-way pressure integration, finite-depth linear waves and slow tidal forcing.
use super::*;

/// An oscillatory contribution to sea level and horizontal current. Positive phase
/// advances a cosine. Use separate entries for currents with a different phase.
#[derive(Clone, Copy, Debug)]
pub struct Constituent {
    pub period_s: f64,
    pub phase: f64,
    pub amplitude_m: f64,
    pub current_amplitude: DVec2,
}
/// Evaluate a quasi-static environment at an epoch, keeping the bed fixed.
/// For varying currents the caller must integrate drift over time separately.
pub fn tide(mut e: Environment, terms: &[Constituent], seconds: f64) -> Result<Environment, Error> {
    if !seconds.is_finite() {
        return Err(Error::Invalid);
    }
    for c in terms {
        if !c.period_s.is_finite() || c.period_s <= 0. {
            return Err(Error::Invalid);
        }
        let factor = (TAU * (seconds % c.period_s) / c.period_s + c.phase).cos();
        e.level += c.amplitude_m * factor;
        e.depth += c.amplitude_m * factor;
        e.current += c.current_amplitude * factor;
    }
    e.validate()?;
    Ok(e)
}

/// Linear, irrotational Airy theory with a uniform drift. Wave chop must be zero.
/// Uses Wheeler stretching from instantaneous water column to mean water column.
#[derive(Clone, Debug)]
pub struct Airy(Analytical);
impl Airy {
    pub fn new(env: Environment, waves: &[Wave]) -> Result<Self, Error> {
        if waves.iter().any(|w| w.chop != 0.)
            || waves.iter().map(|w| w.amplitude).sum::<f64>() >= env.depth
        {
            return Err(Error::Invalid);
        }
        Ok(Self(Analytical::new(env, waves)?))
    }
    /// Share these exact vertical displacements with the analytical renderer.
    pub fn geometry(&self) -> &Analytical {
        &self.0
    }
}
impl OceanField for Airy {
    fn environment(&self) -> Environment {
        self.0.environment()
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            surface_motion: true,
            hydrostatic: self.0.modes().is_empty(),
            fluid_velocity: true,
            fluid_acceleration: true,
            wave_pressure: true,
        }
    }
    fn surface(&self, p: DVec2, t: f64) -> Result<Surface, Error> {
        self.0.surface(p, t)
    }
    fn sample(&self, p: DVec3, t: f64) -> Result<Sample, Error> {
        let mut s = self.0.sample(p, t)?;
        if !s.wet {
            return Ok(s);
        }
        let e = self.environment();
        let z = (p.y - s.surface.position.y) * e.depth / (e.depth + s.surface.position.y - e.level);
        let xz = DVec2::new(p.x, p.z) - e.current * t;
        let mut v = horizontal(e.current);
        let mut acceleration = DVec3::ZERO;
        let mut head = 0.;
        for m in self.0.modes() {
            let (sin, cos) = (m.k * m.direction.dot(xz) - m.omega * t + m.phase).sin_cos();
            // Divide all hyperbolic functions by exp(kh) to stay bounded in deep water.
            let rise = (m.k * z).exp();
            let fall = (-m.k * (2. * e.depth + z)).exp();
            let bottom = -2. * m.k * e.depth;
            let speed = m.amplitude * m.omega / (-bottom.exp_m1());
            v += horizontal(m.direction) * (speed * sin * (rise + fall))
                - DVec3::Y * (speed * cos * (rise - fall));
            acceleration -= horizontal(m.direction) * (speed * m.omega * cos * (rise + fall))
                + DVec3::Y * (speed * m.omega * sin * (rise - fall));
            head += m.amplitude * sin * (rise + fall) / (1. + bottom.exp());
        }
        s.wave_pressure_pa = Some(e.density * e.gravity * head);
        s.gauge_pa = Some(e.density * e.gravity * (e.level - p.y + head));
        s.fluid_acceleration = Some(acceleration);
        s.fluid_velocity = Some(v);
        Ok(s)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub center: DVec3,
    pub outward_area: DVec3,
}
#[derive(Clone, Copy, Default, Debug)]
pub struct Load {
    pub force: DVec3,
    pub moment: DVec3,
    pub wet_area: f64,
}
/// Midpoint quadrature over pre-clipped patches. Missing wet pressure yields None.
pub fn integrate(
    field: &dyn OceanField,
    patches: &[Patch],
    about: DVec3,
    t: f64,
) -> Result<Option<Load>, Error> {
    if !about.is_finite() || !t.is_finite() {
        return Err(Error::Invalid);
    }
    let mut load = Load::default();
    for patch in patches {
        if !patch.outward_area.is_finite() {
            return Err(Error::Invalid);
        }
        let sample = field.sample(patch.center, t)?;
        if !sample.wet {
            continue;
        }
        let Some(f) = pressure_force(&sample, patch.outward_area) else {
            return Ok(None);
        };
        load.force += f;
        load.moment += (patch.center - about).cross(f);
        load.wet_area += patch.outward_area.length();
    }
    Ok(Some(load))
}
/// Submerged volume for volume quadrature at (centroid, volume in m³).
pub fn submerged_volume(
    field: &dyn OceanField,
    volumes: &[(DVec3, f64)],
    t: f64,
) -> Result<f64, Error> {
    let mut total = 0.;
    for &(p, v) in volumes {
        if v < 0. || !v.is_finite() {
            return Err(Error::Invalid);
        }
        if field.sample(p, t)?.wet {
            total += v;
        }
    }
    Ok(total)
}
