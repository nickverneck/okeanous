//! Deterministic SI reference fields. X east, Y up, Z south. Horizontal vectors
//! store (X,Z). Directions point toward travel. Time is seconds from a local epoch.
//!
//! ```
//! use okeanous::*;
//! let ocean = Analytical::new(Environment::default(), &[]).unwrap();
//! assert_eq!(ocean.sample(DVec3::NEG_Y, 0.).unwrap().gauge_pa, Some(1025.*9.81));
//! ```
pub use glam::{DVec2, DVec3};
use std::f64::consts::TAU;

/// Spatially uniform, steady environment. Depth is measured from mean level.
#[derive(Clone, Copy, Debug)]
pub struct Environment {
    pub gravity: f64,
    pub depth: f64,
    pub level: f64,
    pub density: f64,
    pub current: DVec2,
    pub atmosphere_pa: f64,
    pub temperature_c: Option<f64>,
    pub salinity_g_kg: Option<f64>,
}
impl Default for Environment {
    fn default() -> Self {
        Self {
            gravity: 9.81,
            depth: 100.,
            level: 0.,
            density: 1025.,
            current: DVec2::ZERO,
            atmosphere_pa: 101325.,
            temperature_c: None,
            salinity_g_kg: None,
        }
    }
}
impl Environment {
    fn validate(self) -> Result<(), Error> {
        if [self.gravity, self.depth, self.density, self.atmosphere_pa]
            .iter()
            .all(|&v| v.is_finite() && v > 0.)
            && self.level.is_finite()
            && self.current.is_finite()
            && self.temperature_c.is_none_or(f64::is_finite)
            && self.salinity_g_kg.is_none_or(|s| s.is_finite() && s >= 0.)
        {
            Ok(())
        } else {
            Err(Error::Invalid)
        }
    }
    /// Intrinsic angular frequency and group speed in the current frame, k in rad/m.
    pub fn dispersion(self, k: f64) -> (f64, f64) {
        let kh = k * self.depth;
        let th = kh.tanh();
        let w = (self.gravity * k * th).sqrt();
        (w, self.gravity * (th + kh * (1. - th * th)) / (2. * w))
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Error {
    Invalid,
    Folding,
    NoConvergence,
    OutsideTime,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub position: DVec3,
    pub normal: DVec3,
    /// Time derivatives following a fixed surface label, not Eulerian flow.
    pub velocity: Option<DVec3>,
    pub acceleration: Option<DVec3>,
}
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub surface: Surface,
    pub wet: bool,
    /// Gauge pressure in Pa. Unavailable outside water or without a pressure model.
    pub gauge_pa: Option<f64>,
    pub fluid_velocity: Option<DVec3>,
    /// Model-specific material acceleration of water (m/s²), distinct from surface motion.
    pub fluid_acceleration: Option<DVec3>,
    /// Wave-induced pressure relative to the mean hydrostatic column (Pa).
    pub wave_pressure_pa: Option<f64>,
}
#[derive(Clone, Copy, Debug)]
pub struct Capabilities {
    pub surface_motion: bool,
    pub hydrostatic: bool,
    pub fluid_velocity: bool,
    pub fluid_acceleration: bool,
    pub wave_pressure: bool,
}

/// Queries use displaced world coordinates. Snapshot providers can reject stale times.
pub trait OceanField: Send + Sync {
    fn environment(&self) -> Environment;
    fn capabilities(&self) -> Capabilities;
    fn surface(&self, xz: DVec2, t: f64) -> Result<Surface, Error>;
    /// Parametric point for tessellation. Its horizontal position may differ
    /// from the supplied grid coordinate. Use surface() for world queries.
    fn parametric_surface(&self, grid: DVec2, t: f64) -> Result<Surface, Error> {
        self.surface(grid, t)
    }
    fn sample(&self, p: DVec3, t: f64) -> Result<Sample, Error> {
        if !p.is_finite() {
            return Err(Error::Invalid);
        }
        let e = self.environment();
        let surface = self.surface(DVec2::new(p.x, p.z), t)?;
        let h = surface.position.y - p.y;
        let wet = h >= 0. && p.y >= e.level - e.depth;
        let caps = self.capabilities();
        Ok(Sample {
            surface,
            wet,
            gauge_pa: (wet && caps.hydrostatic).then_some(e.gravity * e.density * h),
            fluid_acceleration: (wet && caps.fluid_acceleration && caps.hydrostatic)
                .then_some(DVec3::ZERO),
            wave_pressure_pa: (wet && caps.wave_pressure && caps.hydrostatic).then_some(0.),
            fluid_velocity: (wet && caps.fluid_velocity).then_some(horizontal(e.current)),
        })
    }
    fn batch(&self, positions: &[DVec3], t: f64, out: &mut Vec<Sample>) -> Result<(), Error> {
        out.clear();
        for &p in positions {
            out.push(self.sample(p, t)?)
        }
        Ok(())
    }
}
/// Pressure traction on a small oriented surface patch (area vector points out of body).
pub fn pressure_force(sample: &Sample, area_vector: DVec3) -> Option<DVec3> {
    sample.gauge_pa.map(|p| -p * area_vector)
}
fn horizontal(v: DVec2) -> DVec3 {
    DVec3::new(v.x, 0., v.y)
}
/// A single traveling mode. Zero chop gives a sinusoid, one gives a circular orbit.
#[derive(Clone, Copy, Debug)]
pub struct Wave {
    pub direction: DVec2,
    pub wavelength: f64,
    pub amplitude: f64,
    pub phase: f64,
    pub chop: f64,
}
/// Dispersion and direction resolved once at construction.
#[derive(Clone, Copy, Debug)]
pub struct Mode {
    pub direction: DVec2,
    pub k: f64,
    pub amplitude: f64,
    pub phase: f64,
    pub radius: f64,
    pub omega: f64,
}
#[derive(Clone, Debug)]
pub struct Analytical {
    env: Environment,
    modes: Vec<Mode>,
}
impl Analytical {
    /// An empty wave list produces a flat field with exact hydrostatic pressure.
    pub fn new(env: Environment, waves: &[Wave]) -> Result<Self, Error> {
        env.validate()?;
        let mut modes = Vec::with_capacity(waves.len());
        let mut bound = 0.;
        for w in waves {
            let direction = w.direction.try_normalize().ok_or(Error::Invalid)?;
            let k = TAU / w.wavelength;
            let radius = w.amplitude * w.chop;
            let omega = env.dispersion(k).0;
            if ![w.amplitude, w.chop, k, omega, radius]
                .iter()
                .all(|&a| a.is_finite() && a >= 0.)
                || k == 0.
                || omega == 0.
                || !w.phase.is_finite()
            {
                return Err(Error::Invalid);
            }
            bound += radius * k;
            modes.push(Mode {
                direction,
                k,
                amplitude: w.amplitude,
                phase: w.phase,
                radius,
                omega,
            });
        }
        if bound >= 0.95 {
            return Err(Error::Folding);
        }
        Ok(Self { env, modes })
    }
    pub fn modes(&self) -> &[Mode] {
        &self.modes
    }
    /// Forward map of a Lagrangian label at the epoch, including current drift.
    pub fn forward(&self, label: DVec2, t: f64) -> Surface {
        self.evaluate(label + self.env.current * t, t).0
    }
    // Evaluate at the drifted label and retain the horizontal Jacobian for Newton.
    fn evaluate(&self, q: DVec2, t: f64) -> (Surface, glam::DMat2) {
        let mut p = horizontal(q) + DVec3::Y * self.env.level;
        let mut dx = DVec3::X;
        let mut dz = DVec3::Z;
        let mut v = horizontal(self.env.current);
        let mut a = DVec3::ZERO;
        for m in &self.modes {
            let d = horizontal(m.direction);
            let (s, c) =
                (m.k * m.direction.dot(q - self.env.current * t) - m.omega * t + m.phase).sin_cos();
            let offset = d * (m.radius * c) + DVec3::Y * (m.amplitude * s);
            let derivative = d * (-m.radius * s) + DVec3::Y * (m.amplitude * c);
            p += offset;
            dx += derivative * (m.k * d.x);
            dz += derivative * (m.k * d.z);
            v -= derivative * m.omega;
            a -= offset * m.omega.powi(2);
        }
        (
            Surface {
                position: p,
                normal: dz.cross(dx).normalize(),
                velocity: Some(v),
                acceleration: Some(a),
            },
            glam::DMat2::from_cols_array(&[dx.x, dx.z, dz.x, dz.z]),
        )
    }
}
impl OceanField for Analytical {
    fn environment(&self) -> Environment {
        self.env
    }
    fn capabilities(&self) -> Capabilities {
        let flat = self.modes.is_empty();
        Capabilities {
            surface_motion: true,
            hydrostatic: flat,
            fluid_velocity: flat,
            fluid_acceleration: flat,
            wave_pressure: flat,
        }
    }
    fn parametric_surface(&self, grid: DVec2, t: f64) -> Result<Surface, Error> {
        if !grid.is_finite() || !t.is_finite() {
            return Err(Error::Invalid);
        }
        Ok(self.evaluate(grid, t).0)
    }
    fn surface(&self, xz: DVec2, t: f64) -> Result<Surface, Error> {
        if !xz.is_finite() || !t.is_finite() {
            return Err(Error::Invalid);
        }
        let mut q = xz;
        for _ in 0..16 {
            let (s, j) = self.evaluate(q, t);
            let r = DVec2::new(s.position.x, s.position.z) - xz;
            if r.length_squared() < 1e-20 {
                return Ok(s);
            }
            q -= j.inverse() * r;
        }
        Err(Error::NoConvergence)
    }
}

#[cfg(feature = "spectrum")]
pub mod spectrum;

#[cfg(all(feature = "openfoam", not(target_arch = "wasm32")))]
pub mod openfoam;

#[cfg(feature = "coastal")]
pub mod coastal;
pub mod interaction;

mod stokes;
pub use stokes::Stokes2;
