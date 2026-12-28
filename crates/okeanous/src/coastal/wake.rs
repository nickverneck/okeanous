//! Long-wave response to compact, translating surface-pressure distributions.
use super::*;

#[derive(Clone, Copy, Debug)]
pub struct MovingLoad {
    /// Centre (X,Z) in metres at the start of a call.
    pub center: DVec2,
    /// Prescribed horizontal velocity over the call in m/s.
    pub velocity: DVec2,
    /// Support radius in metres. Use at least two cells.
    pub radius: f64,
    /// Excess pressure in Pa at the centre. The edge has zero pressure and slope.
    pub peak_pa: f64,
}
#[derive(Debug)]
pub struct Exchange {
    pub steps: usize,
    /// Horizontal reaction per supplied source, N s, in input order.
    pub reactions: Vec<DVec2>,
}

impl MovingLoad {
    pub(super) fn validate(&self, grid: Grid, dt: f64) -> Result<(), Error> {
        let end = self.center + self.velocity * dt;
        if !self.center.is_finite()
            || !end.is_finite()
            || !self.velocity.length().is_finite()
            || !self.radius.is_finite()
            || self.radius < 2. * grid.spacing
            || !self.peak_pa.is_finite()
            || self.peak_pa < 0.
        {
            return Err(Error::Invalid);
        }
        let margin = self.radius + grid.spacing;
        for axis in 0..2 {
            let length = grid.size[axis] as f64 * grid.spacing;
            if 2. * margin > length {
                return Err(Error::Invalid);
            }
            if grid.edges[axis] == Edge::Wall {
                let bounds = grid.origin[axis] + margin..=grid.origin[axis] + length - margin;
                if !bounds.contains(&end[axis]) || !bounds.contains(&self.center[axis]) {
                    return Err(Error::Invalid);
                }
            }
        }
        Ok(())
    }
}

impl Coastal {
    pub(super) fn pressure_step(&mut self, load: &MovingLoad, midpoint: f64, dt: f64) -> DVec2 {
        let grid = self.grid;
        let dx = grid.spacing;
        let [nx, nz] = grid.size;
        let center = load.center + load.velocity * midpoint;
        let radius2 = load.radius * load.radius;
        let mut reaction = DVec2::ZERO;
        let pressure =
            |q: DVec2| load.peak_pa * (1. - q.length_squared() / radius2).max(0.).powi(3);
        let ex = DVec2::X * dx;
        let ez = DVec2::Y * dx;
        let period = DVec2::new(nx as f64, nz as f64) * dx;
        for (i, c) in self.cells.iter_mut().enumerate() {
            if c.depth <= DRY {
                continue;
            }
            let mut q = grid.center(i % nx, i / nx) - center;
            for axis in 0..2 {
                if grid.edges[axis] == Edge::Periodic {
                    q[axis] -= period[axis] * (q[axis] / period[axis]).round();
                }
            }
            if q.abs().max_element() > load.radius + dx {
                continue;
            }
            // Integrated gradient of surface pressure. Centred differences
            // telescope on a periodic, fully wet domain even for off-grid motion.
            let grad_dt = DVec2::new(
                pressure(q + ex) - pressure(q - ex),
                pressure(q + ez) - pressure(q - ez),
            ) * (dt / (2. * dx));
            c.discharge -= grad_dt * (c.depth / self.env.density);
            // With variable bed, the remaining pressure impulse goes to the bed.
            reaction += grad_dt * ((c.elevation() - self.env.level) * dx * dx);
        }
        reaction
    }
}
