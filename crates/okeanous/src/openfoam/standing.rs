//! Two-phase laminar standing-wave benchmark for OpenCFD interFoam v2512.
use super::*;
use std::f64::consts::PI;
use std::fmt::Write as _;

fn write_dict(root: &Path, dir: &str, name: &str, class: &str, body: &str) -> io::Result<()> {
    fs::write(
        root.join(dir).join(name),
        format!(
            "FoamFile\n{{ version 2.0; format ascii; class {class}; object {name}; }}\n{body}\n"
        ),
    )
}

#[derive(Clone, Copy, Debug)]
pub struct StandingWave {
    pub tank: Tank,
    pub amplitude: f64,
}
impl Default for StandingWave {
    fn default() -> Self {
        Self {
            tank: Tank {
                length: 8.,
                depth: 1.,
                air: 0.5,
                cells: [80, 30],
            },
            amplitude: 0.05,
        }
    }
}
impl StandingWave {
    pub fn period(self) -> f64 {
        let k = PI / self.tank.length;
        2. * PI / (9.81 * k * (k * self.tank.depth).tanh()).sqrt()
    }
    /// First linear antisymmetric mode of a rectangular reflecting basin.
    pub fn elevation(self, x: f64, t: f64) -> f64 {
        self.amplitude * (PI * x / self.tank.length).cos() * (2. * PI * t / self.period()).cos()
    }
    /// Create a new case. Existing destinations are never overwritten.
    pub fn generate(self, root: &Path) -> io::Result<()> {
        self.generate_with_step_scale(root, 1.)
    }
    /// Refine only the nominal and maximum timestep (0 < scale <= 1).
    pub fn generate_with_step_scale(self, root: &Path, scale: f64) -> io::Result<()> {
        if !(scale > 0. && scale <= 1.) {
            return Err(io::Error::other("invalid step scale"));
        }
        let tank = self.tank;
        let mesh = tank
            .mesh()?
            .replace("inlet { type patch", "inlet { type wall")
            .replace("outlet { type patch", "outlet { type wall");
        let [nx, nz] = tank.cells;
        if !self.amplitude.is_finite()
            || self.amplitude <= 0.
            || self.amplitude >= tank.depth.min(tank.air)
            || nx < 4
            || nz < 4
            || nx.checked_mul(nz).is_none_or(|n| n > 4_000_000)
        {
            return Err(io::Error::other("invalid standing wave"));
        }
        fs::create_dir(root)?;
        for dir in ["system", "0", "constant"] {
            fs::create_dir(root.join(dir))?;
        }
        fs::write(root.join("system/blockMeshDict"), mesh)?;
        let end = self.period();
        let dz = (tank.depth + tank.air) / nz as f64;
        let dt = scale
            * (end / 500.).min(0.2 * dz.min(tank.length / nx as f64) / (9.81 * tank.depth).sqrt());
        let gauge = tank.length / 4.;
        let z = -0.51 * tank.depth;
        write_dict(
            root,
            "system",
            "controlDict",
            "dictionary",
            &format!(
                r#"
application interFoam;
startFrom startTime;
startTime 0;
stopAt endTime;
endTime {end};
deltaT {dt};
writeControl adjustableRunTime;
writeInterval {};
writeFormat ascii;
writePrecision 12;
timePrecision 10;
adjustTimeStep yes;
maxCo 0.4;
maxAlphaCo 0.3;
maxDeltaT {dt};
runTimeModifiable false;
functions
{{
    gauges
    {{
        type probes;
        libs (sampling);
        writeControl timeStep;
        writeInterval 1;
        fields (U p_rgh);
        probeLocations (({gauge} 0.5 {z}));
    }}
}}
"#,
                end / 40.
            ),
        )?;
        write_dict(
            root,
            "system",
            "fvSchemes",
            "dictionary",
            include_str!("schemes"),
        )?;
        write_dict(
            root,
            "system",
            "fvSolution",
            "dictionary",
            include_str!("solvers"),
        )?;
        write_dict(
            root,
            "constant",
            "g",
            "uniformDimensionedVectorField",
            "dimensions [0 1 -2 0 0 0 0]; value (0 0 -9.81);",
        )?;
        write_dict(
            root,
            "constant",
            "turbulenceProperties",
            "dictionary",
            "simulationType laminar;",
        )?;
        write_dict(
            root,
            "constant",
            "transportProperties",
            "dictionary",
            r#"
phases (water air);
water { transportModel Newtonian; nu 1e-6; rho 1025; }
air { transportModel Newtonian; nu 1.5e-5; rho 1.2; }
sigma 0.072;
"#,
        )?;
        // One ungraded block. x varies fastest, followed by the single transverse cell.
        let mut fractions = format!("nonuniform List<scalar>\n{}\n(\n", nx * nz);
        for j in 0..nz {
            for i in 0..nx {
                let x = (i as f64 + 0.5) * tank.length / nx as f64;
                let a = ((self.elevation(x, 0.) + tank.depth) / dz - j as f64).clamp(0., 1.);
                writeln!(fractions, "{a}").unwrap();
            }
        }
        fractions.push(')');
        for (name, dim, initial, walls, top) in [
            (
                "U",
                "0 1 -1",
                "uniform (0 0 0)",
                "type slip;",
                "type pressureInletOutletVelocity; value uniform (0 0 0);",
            ),
            (
                "p_rgh",
                "1 -1 -2",
                "uniform 0",
                "type fixedFluxPressure; value uniform 0;",
                "type totalPressure; p0 uniform 0;",
            ),
            (
                "alpha.water",
                "0 0 0",
                fractions.as_str(),
                "type zeroGradient;",
                "type inletOutlet; inletValue uniform 0; value uniform 0;",
            ),
        ] {
            write_dict(
                root,
                "0",
                name,
                if name == "U" {
                    "volVectorField"
                } else {
                    "volScalarField"
                },
                &format!(
                    r#"
dimensions [{dim} 0 0 0 0];
internalField {initial};
boundaryField
{{
    "(inlet|outlet|bed)" {{ {walls} }}
    sides {{ type empty; }}
    atmosphere {{ {top} }}
}}
"#
                ),
            )?;
        }
        Ok(())
    }

    /// Integrate water fraction through each column. Works only for this serial ASCII case.
    pub fn comparison(self, root: &Path, out: &mut impl io::Write) -> io::Result<()> {
        let tank = self.tank;
        let [nx, nz] = tank.cells.map(|n| n as usize);
        let mut rows = vec![];
        for dir in fs::read_dir(root)? {
            let dir = dir?;
            let Ok(t) = dir.file_name().to_string_lossy().parse::<f64>() else {
                continue;
            };
            let raw = fs::read_to_string(dir.path().join("alpha.water"))?;
            let invalid = || io::Error::other("expected block-ordered ASCII alpha.water");
            let list = raw
                .split_once("internalField")
                .and_then(|s| s.1.split_once('('))
                .and_then(|s| s.1.split_once(')'))
                .ok_or_else(invalid)?
                .0;
            let mut eta = vec![-tank.depth; nx];
            let mut n = 0;
            for value in list.split_whitespace() {
                let a = value
                    .parse::<f64>()
                    .ok()
                    .filter(|x| x.is_finite())
                    .ok_or_else(invalid)?;
                eta[n % nx] += a * (tank.depth + tank.air) / nz as f64;
                n += 1;
            }
            if n != nx * nz {
                return Err(invalid());
            }
            let mode = eta
                .iter()
                .enumerate()
                .map(|(i, h)| h * (PI * (i as f64 + 0.5) / nx as f64).cos())
                .sum::<f64>()
                * 2.
                / nx as f64;
            rows.push((t, mode, eta.iter().sum::<f64>() * tank.length / nx as f64));
        }
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        if rows.last().is_none_or(|r| r.0 < self.period() * 0.999) {
            return Err(io::Error::other("incomplete tank run"));
        }
        writeln!(out, "time_s,vof_mode_m,linear_mode_m,volume_error_m3")?;
        for (t, m, v) in rows {
            writeln!(out, "{t},{m},{},{v}", self.elevation(0., t))?;
        }
        Ok(())
    }
}
/// Read the latest solver progress from a log, including while a job is active.
#[derive(Default, Debug)]
pub struct Progress {
    pub time: Option<f64>,
    pub pressure_residual: Option<f64>,
    pub ended: bool,
}
impl Progress {
    pub fn parse(text: &str) -> Self {
        let mut p = Self::default();
        for l in text.lines() {
            if let Some(t) = l.strip_prefix("Time = ") {
                p.time = t.trim().parse().ok();
            }
            if l.contains("Solving for p_rgh,")
                && let Some((_, tail)) = l.split_once("Final residual = ")
            {
                p.pressure_residual = tail.split(',').next().and_then(|s| s.parse().ok());
            }
            if l.trim() == "End" {
                p.ended = true;
            }
        }
        p
    }
}

/// Export the benchmark gauge in Okeanous axes. Reduced pressure remains unconverted.
pub fn export_gauge(root: &Path, out: &mut impl io::Write) -> io::Result<()> {
    let probes = root.join("postProcessing/gauges/0");
    let pressure = scalar_probe(&fs::read_to_string(probes.join("p_rgh"))?, 1)?;
    let u = fs::read_to_string(probes.join("U"))?.replace(['(', ')'], " ");
    let [x, y, z] = [
        scalar_probe(&u, 1)?,
        scalar_probe(&u, 2)?,
        scalar_probe(&u, 3)?,
    ];
    if pressure.is_empty()
        || [x.len(), y.len(), z.len()]
            .iter()
            .any(|&n| n != pressure.len())
    {
        return Err(io::Error::other("missing gauge rows"));
    }
    writeln!(out, "time_s,p_rgh_pa,u_east_m_s,u_up_m_s,u_south_m_s")?;
    for (i, [t, p]) in pressure.into_iter().enumerate() {
        if [x[i], y[i], z[i]].iter().any(|v| v[0] != t) {
            return Err(io::Error::other("misaligned gauge times"));
        }
        writeln!(out, "{t},{p},{},{},{}", x[i][1], z[i][1], -y[i][1])?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closed_tank() {
        let w = StandingWave::default();
        assert!((w.elevation(0., 0.) + w.elevation(0., w.period() / 2.)).abs() < 1e-14);
        let p = Progress::parse(
            "Time = 0.5\nPCG: Solving for p_rgh, Initial residual = 0.01, Final residual = 5e-9, No Iterations 12\nEnd\n",
        );
        assert!(p.ended);
        assert_eq!(p.time, Some(0.5));
        assert_eq!(p.pressure_residual, Some(5e-9));
    }
}
