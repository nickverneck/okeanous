//! One-way offshore forcing through the incoming shallow-water characteristic.
use super::*;
use crate::spectrum::Spectral;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outlet {
    /// Free-slip wall, including a sloping beach or dry shore.
    Wall,
    /// Subcritical radiation into water at mean level on the far X edge.
    Radiating,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BoundaryBudget {
    pub modes: usize,
    /// Fraction of offshore modal variance retained, without renormalization.
    pub variance_fraction: f64,
    /// Net volumes into the grid through low and high X, respectively (m³).
    pub volume_m3: [f64; 2],
    /// Net impulses into the grid including hydrostatic thrust at each X edge (N s).
    pub impulse_ns: [DVec2; 2],
    /// Estimated mechanical energy entering through each X edge (J).
    pub energy_j: [f64; 2],
}

#[derive(Clone)]
struct Incident {
    k: DVec2,
    omega: f64,
    phase: f64,
    amplitude: f64,
    velocity_per_m: DVec2,
}

#[derive(Clone)]
pub(super) struct Inlet {
    modes: Vec<Incident>,
    start: f64,
    ramp: f64,
    budget: BoundaryBudget,
    energy_flux: [f64; 2],
    open: bool,
    pub(super) faces: Vec<[Flux; 2]>,
}

impl Coastal {
    /// Replace the low-X wall with incoming +X long waves from a spectral field.
    /// Optionally open high X. Ramp from the current time over ramp_s seconds.
    /// Requires matching stationary environments and a uniform wet inlet bed.
    /// The selected offshore modes are copied, preserving absolute phase.
    pub fn connect_spectrum(
        &mut self,
        ocean: &Spectral,
        ramp_s: f64,
        outlet: Outlet,
    ) -> Result<BoundaryBudget, Error> {
        let e = self.env;
        let offshore = ocean.environment();
        let [nx, nz] = self.grid.size;
        let open = outlet == Outlet::Radiating;
        if !ramp_s.is_finite()
            || ramp_s < 0.
            || self.grid.edges[0] != Edge::Wall
            || nx < 2
            || e.depth != offshore.depth
            || e.level != offshore.level
            || e.gravity != offshore.gravity
            || e.density != offshore.density
            || e.current != DVec2::ZERO
            || offshore.current != DVec2::ZERO
            || self.cells.chunks_exact(nx).any(|row| {
                (row[0].bed - (e.level - e.depth)).abs() > 1e-10
                    || row[0].depth <= DRY
                    || (open && (row[nx - 1].depth <= DRY || row[nx - 1].bed >= e.level - DRY))
            })
        {
            return Err(Error::Invalid);
        }
        let mut total = 0.;
        let mut kept = 0.;
        let mut modes = Vec::new();
        for bin in ocean.bins() {
            total += bin.variance;
            let k = bin.wavevector;
            let kh = k.length() * e.depth;
            // Long, resolved, incoming modes within 45 degrees of normal.
            if bin.variance == 0.
                || k.x < k.y.abs()
                || kh > 0.5
                || k.length() * self.grid.spacing > TAU / 16.
            {
                continue;
            }
            let cycles = k.y * self.grid.spacing * nz as f64 / TAU;
            if self.grid.edges[1] == Edge::Periodic && (cycles - cycles.round()).abs() > 1e-9 {
                return Err(Error::Invalid);
            }
            kept += bin.variance;
            modes.push(Incident {
                k,
                omega: bin.omega,
                phase: bin.phase,
                amplitude: (2. * bin.variance).sqrt(),
                velocity_per_m: k.normalize() * (bin.omega / kh),
            });
        }
        if modes.is_empty() || !total.is_finite() {
            return Err(Error::Invalid);
        }
        let budget = BoundaryBudget {
            modes: modes.len(),
            variance_fraction: kept / total,
            ..Default::default()
        };
        self.inlet = Some(Inlet {
            modes,
            start: self.t,
            ramp: ramp_s,
            budget,
            energy_flux: [0.; 2],
            open,
            faces: vec![[Flux::default(); 2]; nz],
        });
        Ok(budget)
    }

    /// Running totals since the last successful connection.
    pub fn boundary_budget(&self) -> Option<BoundaryBudget> {
        self.inlet.as_ref().map(|b| b.budget)
    }

    /// Restore the original X walls and return the final budget.
    pub fn disconnect_spectrum(&mut self) -> Option<BoundaryBudget> {
        self.inlet.take().map(|b| b.budget)
    }
}

// Sign is +1 at low X, -1 at high X. Preserve the outgoing invariant
// from the interior and take only the incoming invariant from the target.
fn characteristic(c: Column, h: f64, u: DVec2, sign: f64, g: f64) -> Result<Column, Error> {
    let v = c.velocity().x;
    let speed = (g * c.depth).sqrt();
    if c.depth <= DRY || v.abs() >= speed || h <= DRY {
        return Err(Error::NoConvergence);
    }
    let incoming = u.x + sign * 2. * (g * h).sqrt();
    let outgoing = v - sign * 2. * speed;
    let ux = 0.5 * (incoming + outgoing);
    let wave_speed = 0.25 * sign * (incoming - outgoing);
    let depth = wave_speed.powi(2) / g;
    let state = Column {
        depth,
        bed: c.bed,
        discharge: depth * DVec2::new(ux, u.y),
    };
    if !state.valid() || depth <= DRY || ux.abs() >= wave_speed {
        return Err(Error::NoConvergence);
    }
    Ok(state)
}

// Rusanov numerical entropy flux at a boundary with equal bed on both sides.
fn power(a: Column, b: Column, e: Environment) -> f64 {
    let physical = |c: Column| {
        let v = c.velocity();
        let flux =
            c.discharge.x * (0.5 * v.length_squared() + e.gravity * (c.elevation() - e.level));
        (flux, v.x.abs() + (e.gravity * c.depth).sqrt())
    };
    let (fa, sa) = physical(a);
    let (fb, sb) = physical(b);
    0.5 * (fa + fb - sa.max(sb) * (b.energy(e) - a.energy(e)))
}

impl Inlet {
    pub(super) fn prepare(
        &mut self,
        cells: &[Column],
        grid: Grid,
        env: Environment,
        time: f64,
    ) -> Result<f64, Error> {
        let gain = if self.ramp > 0. && time - self.start < self.ramp {
            (0.25 * TAU * ((time - self.start) / self.ramp))
                .sin()
                .powi(2)
        } else {
            1.
        };
        self.energy_flux = [0.; 2];
        let mut speed = 0_f64;
        let mut include = |c: Column| {
            speed = speed.max(c.velocity().abs().max_element() + (env.gravity * c.depth).sqrt());
        };
        let nx = grid.size[0];
        for (z, row) in cells.chunks_exact(nx).enumerate() {
            let p = DVec2::new(grid.origin.x, grid.center(0, z).y);
            let mut eta = 0.;
            let mut u = DVec2::ZERO;
            for m in &self.modes {
                let y = gain * m.amplitude * (m.k.dot(p) + m.phase - m.omega * time).cos();
                eta += y;
                u += y * m.velocity_per_m;
            }
            let left = characteristic(row[0], env.depth + eta, u, 1., env.gravity)?;
            let c = row[nx - 1];
            let right = if self.open {
                characteristic(
                    c,
                    env.level - c.bed,
                    DVec2::Y * c.velocity().y,
                    -1.,
                    env.gravity,
                )?
            } else {
                c.reflected(DVec2::X)
            };
            include(left);
            include(right);
            self.energy_flux[0] += power(left, row[0], env);
            self.energy_flux[1] -= power(c, right, env);
            self.faces[z] = [
                face(left, row[0], DVec2::X, env.gravity),
                face(c, right, DVec2::X, env.gravity),
            ];
        }
        Ok(speed)
    }

    pub(super) fn record(&mut self, area_time: f64, density: f64) {
        for (energy, flux) in self.budget.energy_j.iter_mut().zip(self.energy_flux) {
            *energy += area_time * density * flux;
        }
        for [l, r] in &self.faces {
            self.budget.volume_m3[0] += area_time * l.volume;
            self.budget.volume_m3[1] -= area_time * r.volume;
            self.budget.impulse_ns[0] += density * area_time * l.right;
            self.budget.impulse_ns[1] -= density * area_time * r.left;
        }
    }
}
