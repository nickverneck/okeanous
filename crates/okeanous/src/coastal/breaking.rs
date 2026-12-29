//! Experimental rise-rate detector and momentum-conserving eddy viscosity.
use super::*;

/// Dimensionless activation and release rates relative to √(g h).
/// The mixing length coefficient enters the viscosity quadratically.
#[derive(Clone, Copy, Debug)]
pub struct Breaking {
    pub onset: f64,
    pub release: f64,
    pub mixing: f64,
    /// Exponential averaging time for the rise rate (s). Zero uses one substep.
    pub filter_s: f64,
}

impl Default for Breaking {
    fn default() -> Self {
        Self {
            onset: 0.65,
            release: 0.15,
            mixing: 1.2,
            filter_s: 0.,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BreakerReport {
    /// Active cells at the end of the last substep.
    pub active: usize,
    /// Cumulative transitions from inactive to active, counted per cell.
    pub activations: u64,
    /// Cumulative kinetic energy removed by mixing alone, in joules.
    pub dissipated_j: f64,
}

#[derive(Clone)]
pub(super) struct BreakingState {
    config: Breaking,
    viscosity: Vec<f64>,
    rates: Vec<f64>,
    totals: BreakerReport,
}

impl Coastal {
    /// Enable the experimental closure, resetting its counters and hysteresis.
    /// The default solver allocates no breaking state.
    pub fn set_breaking(&mut self, config: Option<Breaking>) -> Result<(), Error> {
        self.breaking = if let Some(c) = config {
            if !c.onset.is_finite()
                || !(0. < c.release && c.release < c.onset)
                || !c.mixing.powi(2).is_finite()
                || c.mixing <= 0.
                || !c.filter_s.is_finite()
                || c.filter_s < 0.
            {
                return Err(Error::Invalid);
            }
            Some(BreakingState {
                config: c,
                viscosity: vec![0.; self.cells.len()],
                rates: vec![0.; self.cells.len()],
                totals: BreakerReport::default(),
            })
        } else {
            None
        };
        Ok(())
    }

    pub fn breaker_report(&self) -> Option<BreakerReport> {
        self.breaking.as_ref().map(|s| s.totals)
    }

    /// Last substep's cell viscosities (m²/s) in columns() order. Zero means inactive.
    pub fn eddy_viscosity(&self) -> Option<&[f64]> {
        self.breaking.as_ref().map(|s| s.viscosity.as_slice())
    }
}

impl BreakingState {
    pub(super) fn mix(
        &mut self,
        old: &[Column],
        cells: &mut [Column],
        grid: Grid,
        env: Environment,
        dt: f64,
    ) {
        self.totals.active = 0;
        let cfg = self.config;
        let weight = if cfg.filter_s > 0. {
            -(-dt / cfg.filter_s).exp_m1()
        } else {
            1.
        };
        for (((a, b), nu), rate) in old
            .iter()
            .zip(&*cells)
            .zip(&mut self.viscosity)
            .zip(&mut self.rates)
        {
            let was_active = *nu > 0.;
            let threshold = if was_active { cfg.release } else { cfg.onset };
            if a.depth <= DRY || b.depth <= DRY {
                *nu = 0.;
                *rate = 0.;
                continue;
            }
            *rate = (1. - weight) * *rate + weight * ((b.depth - a.depth) / dt);
            let rise = *rate;
            if rise >= threshold * (env.gravity * a.depth).sqrt() {
                *nu = cfg.mixing.powi(2) * b.depth * rise;
                self.totals.active += 1;
                self.totals.activations += u64::from(!was_active);
            } else {
                *nu = 0.;
            }
        }
        if self.totals.active == 0 {
            return;
        }

        let [nx, nz] = grid.size;
        let dx2 = grid.spacing.powi(2);
        // Symmetric half sweeps over all wet faces. Each pair solves the
        // velocity difference exactly with frozen depths and viscosity.
        let mut exchange = |i: usize, j: usize| {
            let nu = 0.5 * (self.viscosity[i] + self.viscosity[j]);
            if nu == 0. {
                return;
            }
            let (a, b) = (cells[i], cells[j]);
            if a.depth <= DRY || b.depth <= DRY {
                return;
            }
            let reduced = a.depth * b.depth / (a.depth + b.depth);
            // Harmonic face depth = 2 * reduced. Each sweep lasts dt/2.
            let fraction = -(-nu * dt / dx2).exp_m1();
            let delta = b.velocity() - a.velocity();
            let dq = reduced * fraction * delta;
            cells[i].discharge += dq;
            cells[j].discharge -= dq;
            self.totals.dissipated_j += 0.5
                * env.density
                * dx2
                * reduced
                * delta.length_squared()
                * fraction
                * (2. - fraction);
        };
        for reverse in [false, true] {
            for pass in 0..2 {
                let axis = if reverse { 1 - pass } else { pass };
                let (len, stride) = [(nx, 1), (nz, nx)][axis];
                if len == 1 {
                    continue;
                }
                for idx in 0..old.len() {
                    let i = if reverse { old.len() - 1 - idx } else { idx };
                    if i / stride % len + 1 < len {
                        exchange(i, i + stride);
                    } else if grid.edges[axis] == Edge::Periodic {
                        exchange(i, i - (len - 1) * stride);
                    }
                }
            }
        }
    }
}
