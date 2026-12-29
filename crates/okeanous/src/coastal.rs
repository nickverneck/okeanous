//! Finite-volume shallow water on a uniform local XZ grid.
//! Free-slip reflecting shores or periodic edges. Surface queries are cell centred.
use super::*;

const DRY: f64 = 1e-7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Wall,
    Periodic,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Column {
    /// Bed elevation relative to the local datum, in metres.
    pub bed: f64,
    /// Layer thickness, in metres.
    pub depth: f64,
    /// Depth times horizontal velocity, in m²/s.
    pub discharge: DVec2,
}
impl Column {
    pub fn elevation(self) -> f64 {
        self.bed + self.depth
    }
    pub fn velocity(self) -> DVec2 {
        if self.depth > DRY {
            self.discharge / self.depth
        } else {
            DVec2::ZERO
        }
    }
    // Mechanical energy per unit density and area relative to still water.
    fn energy(self, env: Environment) -> f64 {
        let above = self.bed - env.level;
        let potential = (self.depth + above.min(0.)).powi(2) + 2. * self.depth * above.max(0.);
        0.5 * (self.discharge.dot(self.velocity()) + env.gravity * potential)
    }
    fn valid(self) -> bool {
        self.depth.is_finite()
            && self.bed.is_finite()
            && self.discharge.is_finite()
            && self.depth >= 0.
            && (self.depth > DRY || self.discharge == DVec2::ZERO)
    }
    fn reflected(mut self, n: DVec2) -> Self {
        self.discharge -= 2. * n * self.discharge.dot(n);
        self
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub origin: DVec2,
    pub size: [usize; 2],
    pub spacing: f64,
    pub edges: [Edge; 2],
}
impl Grid {
    pub fn center(&self, x: usize, z: usize) -> DVec2 {
        self.origin + self.spacing * DVec2::new(x as f64 + 0.5, z as f64 + 0.5)
    }
    fn index(&self, p: DVec2) -> Result<usize, Error> {
        let c = ((p - self.origin) / self.spacing).floor();
        if !c.is_finite()
            || c.min_element() < 0.
            || c.x >= self.size[0] as f64
            || c.y >= self.size[1] as f64
        {
            return Err(Error::Invalid);
        }
        Ok(c.y as usize * self.size[0] + c.x as usize)
    }
}
/// Extensive momentum transfer. Return the reaction impulse to a rigid-body solver.
pub trait MomentumSink {
    fn impulse(&mut self, p: DVec2, impulse_ns: DVec2) -> Result<DVec2, Error>;
}

#[derive(Clone)]
pub struct Coastal {
    grid: Grid,
    env: Environment,
    cells: Vec<Column>,
    next: Vec<Column>,
    t: f64,
    breaking: Option<BreakingState>,
    #[cfg(feature = "spectrum")]
    inlet: Option<inlet::Inlet>,
}
impl Coastal {
    /// The initializer receives the world-space centre of each control volume.
    pub fn new(
        grid: Grid,
        env: Environment,
        mut init: impl FnMut(DVec2) -> Column,
    ) -> Result<Self, Error> {
        env.validate()?;
        let [nx, nz] = grid.size;
        let count = nx.checked_mul(nz).ok_or(Error::Invalid)?;
        if count == 0 || !grid.origin.is_finite() || !grid.spacing.is_finite() || grid.spacing <= 0.
        {
            return Err(Error::Invalid);
        }
        let mut cells = Vec::new();
        cells.try_reserve_exact(count).map_err(|_| Error::Invalid)?;
        for j in 0..nz {
            for i in 0..nx {
                let v = init(grid.center(i, j));
                if !v.valid() {
                    return Err(Error::Invalid);
                }
                cells.push(v);
            }
        }
        Ok(Self {
            grid,
            env,
            next: cells.clone(),
            cells,
            t: 0.,
            breaking: None,
            #[cfg(feature = "spectrum")]
            inlet: None,
        })
    }
    pub fn grid(&self) -> Grid {
        self.grid
    }
    pub fn columns(&self) -> &[Column] {
        &self.cells
    }
    pub fn column(&self, p: DVec2) -> Result<Column, Error> {
        Ok(self.cells[self.grid.index(p)?])
    }
    pub fn seconds(&self) -> f64 {
        self.t
    }
    pub fn volume(&self) -> f64 {
        self.cells.iter().map(|c| c.depth).sum::<f64>() * self.grid.spacing.powi(2)
    }
    /// Depth-integrated kinetic and gravitational energy above the still lake (J).
    pub fn mechanical_energy_j(&self) -> f64 {
        self.cells.iter().map(|c| c.energy(self.env)).sum::<f64>()
            * (self.env.density * self.grid.spacing.powi(2))
    }
    pub fn momentum(&self) -> DVec2 {
        self.cells.iter().map(|c| c.discharge).sum::<DVec2>()
            * (self.env.density * self.grid.spacing.powi(2))
    }
    /// Exchange water between two control volumes, advecting its momentum.
    pub fn displace(&mut self, from: DVec2, to: DVec2, m3: f64) -> Result<(), Error> {
        let i = self.grid.index(from)?;
        let j = self.grid.index(to)?;
        let dh = m3 / self.grid.spacing.powi(2);
        if !dh.is_finite() || dh < 0. || dh > self.cells[i].depth || i == j {
            return Err(Error::Invalid);
        }
        let q = dh * self.cells[i].velocity();
        let mut a = self.cells[i];
        let mut b = self.cells[j];
        a.depth -= dh;
        a.discharge -= q;
        b.depth += dh;
        b.discharge += q;
        if a.depth == 0. {
            a.discharge = DVec2::ZERO;
        }
        if !a.valid() || !b.valid() {
            return Err(Error::Invalid);
        }
        self.cells[i] = a;
        self.cells[j] = b;
        Ok(())
    }
    /// Implicit quadratic drag on one patch. Relative motion relaxes without
    /// overshoot. The caller applies the returned reaction to the moving body.
    pub fn drag(
        &mut self,
        p: DVec2,
        body_velocity: DVec2,
        cd_area: f64,
        dt: f64,
    ) -> Result<DVec2, Error> {
        let c = self.column(p)?;
        if !body_velocity.is_finite()
            || !cd_area.is_finite()
            || cd_area < 0.
            || !dt.is_finite()
            || dt < 0.
        {
            return Err(Error::Invalid);
        }
        if c.depth <= DRY {
            return Ok(DVec2::ZERO);
        }
        let rel = body_velocity - c.velocity();
        let mass = self.env.density * c.depth * self.grid.spacing.powi(2);
        let f = 0.5 * self.env.density * cd_area * dt * rel.length() / mass;
        self.impulse(
            p,
            mass * (2. * f / (1. + 2. * f + (1. + 4. * f).sqrt())) * rel,
        )
    }
    /// Advance by a requested interval, taking as many CFL-limited steps as needed.
    pub fn advance(&mut self, seconds: f64) -> Result<usize, Error> {
        Ok(self.advance_loaded(seconds, &[])?.steps)
    }

    /// Apply moving surface pressure sources through all CFL substeps.
    /// Source centres refer to the beginning of this call. The caller owns
    /// body integration and applies each returned horizontal impulse once.
    pub fn advance_loaded(
        &mut self,
        seconds: f64,
        loads: &[MovingLoad],
    ) -> Result<Exchange, Error> {
        let start = self.t;
        let mut speed_limit = 0.0_f64;
        let mut force_limit = 0.0;
        for load in loads {
            load.validate(self.grid, seconds)?;
            speed_limit = speed_limit.max(load.velocity.length());
            // |grad p| <= 2 * peak / radius for the compact cubic.
            force_limit += 2. * load.peak_pa / (self.env.density * load.radius);
        }
        let mut reactions = vec![DVec2::ZERO; loads.len()];
        let end = self.t + seconds;
        if !end.is_finite() || seconds < 0. {
            return Err(Error::Invalid);
        }
        let mut steps = 0;
        while self.t < end {
            let mut speed: f64 = 0.;
            for c in &self.cells {
                speed = speed
                    .max(c.velocity().abs().max_element() + (self.env.gravity * c.depth).sqrt());
            }
            #[cfg(feature = "spectrum")]
            if let Some(inlet) = &mut self.inlet {
                speed = speed.max(inlet.prepare(&self.cells, self.grid, self.env, self.t)?);
            }
            let dx = self.grid.spacing;
            let dt = (end - self.t)
                .min(0.4 * dx / speed)
                .min(0.4 * dx / speed_limit)
                .min((0.2 * dx / force_limit).sqrt());
            if dt <= 0. || dt + self.t == self.t {
                return Err(Error::NoConvergence);
            }
            self.step(dt)?;
            for (load, impulse) in loads.iter().zip(&mut reactions) {
                *impulse += self.pressure_step(load, self.t - start + dt * 0.5, dt);
            }
            self.t += dt;
            steps += 1;
        }
        Ok(Exchange { steps, reactions })
    }
    fn boundary_face(&self, i: usize, n: DVec2, low: bool) -> Flux {
        #[cfg(feature = "spectrum")]
        if n == DVec2::X
            && let Some(inlet) = &self.inlet
        {
            return inlet.faces[i / self.grid.size[0]][usize::from(!low)];
        }
        let a = self.cells[i];
        if low {
            face(a.reflected(n), a, n, self.env.gravity)
        } else {
            face(a, a.reflected(n), n, self.env.gravity)
        }
    }
    fn step(&mut self, dt: f64) -> Result<(), Error> {
        self.next.copy_from_slice(&self.cells);
        let [nx, nz] = self.grid.size;
        let g = self.env.gravity;
        let ratio = dt / self.grid.spacing;
        for (axis, n, stride, len) in [(0, DVec2::X, 1, nx), (1, DVec2::Y, nx, nz)] {
            for (i, &a) in self.cells.iter().enumerate() {
                let k = i / stride % len;
                if k == 0 && self.grid.edges[axis] == Edge::Wall {
                    let f = self.boundary_face(i, n, true);
                    self.next[i].depth += ratio * f.volume;
                    self.next[i].discharge += ratio * f.right;
                }
                let j = if k + 1 < len {
                    i + stride
                } else if self.grid.edges[axis] == Edge::Periodic {
                    i - (len - 1) * stride
                } else {
                    let f = self.boundary_face(i, n, false);
                    self.next[i].depth -= ratio * f.volume;
                    self.next[i].discharge -= ratio * f.left;
                    continue;
                };
                let f = face(a, self.cells[j], n, g);
                self.next[i].depth -= ratio * f.volume;
                self.next[j].depth += ratio * f.volume;
                self.next[i].discharge -= ratio * f.left;
                self.next[j].discharge += ratio * f.right;
            }
        }
        for c in &mut self.next {
            if c.depth < -1e-12 || !c.depth.is_finite() || !c.discharge.is_finite() {
                return Err(Error::NoConvergence);
            }
            if c.depth <= DRY {
                c.discharge = DVec2::ZERO;
                c.depth = c.depth.max(0.);
            }
        }
        #[cfg(feature = "spectrum")]
        if let Some(inlet) = &mut self.inlet {
            inlet.record(self.grid.spacing * dt, self.env.density);
        }
        if let Some(state) = &mut self.breaking {
            state.mix(&self.cells, &mut self.next, self.grid, self.env, dt);
        }
        std::mem::swap(&mut self.next, &mut self.cells);
        Ok(())
    }
    fn surface_cell(&self, p: DVec2) -> Result<Surface, Error> {
        let i = self.grid.index(p)?;
        let [nx, nz] = self.grid.size;
        let gradient = |stride: usize, len: usize, axis: usize| {
            let k = i / stride % len;
            let periodic = self.grid.edges[axis] == Edge::Periodic;
            let l = if k > 0 {
                i - stride
            } else if periodic {
                i + (len - 1) * stride
            } else {
                i
            };
            let r = if k + 1 < len {
                i + stride
            } else if periodic {
                i - (len - 1) * stride
            } else {
                i
            };
            (self.cells[r].elevation() - self.cells[l].elevation()) / (2. * self.grid.spacing)
        };
        Ok(Surface {
            position: DVec3::new(p.x, self.cells[i].elevation(), p.y),
            normal: DVec3::new(-gradient(1, nx, 0), 1., -gradient(nx, nz, 1)).normalize(),
            velocity: None,
            acceleration: None,
        })
    }
}
impl MomentumSink for Coastal {
    fn impulse(&mut self, p: DVec2, impulse_ns: DVec2) -> Result<DVec2, Error> {
        let i = self.grid.index(p)?;
        let c = &mut self.cells[i];
        let next = c.discharge + impulse_ns / (self.env.density * self.grid.spacing.powi(2));
        if c.depth <= DRY || !next.is_finite() {
            return Err(Error::Invalid);
        }
        c.discharge = next;
        Ok(-impulse_ns)
    }
}
impl OceanField for Coastal {
    fn environment(&self) -> Environment {
        self.env
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            surface_motion: false,
            hydrostatic: true,
            fluid_velocity: true,
            fluid_acceleration: false,
            wave_pressure: false,
        }
    }
    /// Dry cells return bed elevation. Check wetness or column depth before use.
    fn surface(&self, p: DVec2, t: f64) -> Result<Surface, Error> {
        if t != self.t {
            return Err(Error::OutsideTime);
        }
        self.surface_cell(p)
    }
    fn sample(&self, p: DVec3, t: f64) -> Result<Sample, Error> {
        if !p.is_finite() {
            return Err(Error::Invalid);
        }
        let xz = DVec2::new(p.x, p.z);
        let surface = self.surface(xz, t)?;
        let c = self.column(xz)?;
        let wet = c.depth > DRY && p.y >= c.bed && p.y <= c.elevation();
        Ok(Sample {
            fluid_acceleration: None,
            wave_pressure_pa: None,
            surface,
            wet,
            fluid_velocity: wet.then(|| horizontal(c.velocity())),
            gauge_pa: wet.then_some(self.env.gravity * self.env.density * (c.elevation() - p.y)),
        })
    }
}

#[derive(Clone, Copy, Default)]
struct Flux {
    volume: f64,
    left: DVec2,
    right: DVec2,
}
/// Hydrostatic reconstruction plus a local Lax–Friedrichs (Rusanov) flux.
/// Both sides receive the same mass flux but distinct pressure corrections.
fn face(a: Column, b: Column, n: DVec2, g: f64) -> Flux {
    let sill = a.bed.max(b.bed);
    let ha = (a.elevation() - sill).max(0.);
    let hb = (b.elevation() - sill).max(0.);
    let ua = a.velocity();
    let ub = b.velocity();
    let va = ua.dot(n);
    let vb = ub.dot(n);
    let speed = (va.abs() + (g * ha).sqrt()).max(vb.abs() + (g * hb).sqrt());
    let qa = ua * ha;
    let qb = ub * hb;
    let volume = 0.5 * (ha * va + hb * vb - speed * (hb - ha));
    let q = 0.5 * (qa * va + qb * vb - speed * (qb - qa)) + 0.25 * g * (ha * ha + hb * hb) * n;
    Flux {
        volume,
        left: q + 0.5 * g * (a.depth * a.depth - ha * ha) * n,
        right: q + 0.5 * g * (b.depth * b.depth - hb * hb) * n,
    }
}

mod transect;
pub use transect::{RayPoint, Transect};

mod wake;
pub use wake::{Exchange, MovingLoad};

mod breaking;
use breaking::BreakingState;
pub use breaking::{BreakerReport, Breaking};

#[cfg(feature = "spectrum")]
mod inlet;
#[cfg(feature = "spectrum")]
pub use inlet::{BoundaryBudget, Outlet};
