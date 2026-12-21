//! Experimental process boundary for trusted, locally prepared OpenFOAM cases.
//! No GPL solver code, solver download, environment sourcing or shell execution.
use std::{
    env,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::{Child, Command},
};

#[derive(Debug)]
pub struct Installation {
    pub version: Option<String>,
    pub block_mesh: Option<PathBuf>,
    pub inter_foam: Option<PathBuf>,
    pub foam_run: Option<PathBuf>,
}
/// Inspect the active OpenFOAM shell environment. Does not run any programs.
pub fn discover() -> Installation {
    let paths = env::var_os("PATH").unwrap_or_default();
    let find = |name: &str| {
        env::split_paths(&paths)
            .map(|p| p.join(name))
            .find(|p| p.is_file())
            .and_then(|p| p.canonicalize().ok())
    };
    Installation {
        version: env::var("WM_PROJECT_VERSION").ok(),
        block_mesh: find("blockMesh"),
        inter_foam: find("interFoam"),
        foam_run: find("foamRun"),
    }
}

/// Two-dimensional x–vertical section with a single transverse cell.
/// Coordinates in the dictionary are (east, north, up).
#[derive(Debug, Clone, Copy)]
pub struct Tank {
    pub length: f64,
    pub depth: f64,
    pub air: f64,
    pub cells: [u32; 2],
}
impl Tank {
    /// Generate a blockMesh dictionary only. A matching solver case is still required.
    pub fn mesh(self) -> io::Result<String> {
        let Self {
            length: l,
            depth: d,
            air: h,
            cells: [nx, nz],
        } = self;
        if ![l, d, h].iter().all(|v| v.is_finite() && *v > 0.) || nx == 0 || nz == 0 {
            return Err(io::Error::other("invalid tank dimensions"));
        }
        Ok(format!(
            r#"FoamFile
{{
    version 2.0;
    format ascii;
    class dictionary;
    object blockMeshDict;
}}
scale 1;
vertices
(
    (0 0 -{d}) ({l} 0 -{d}) ({l} 1 -{d}) (0 1 -{d})
    (0 0 {h}) ({l} 0 {h}) ({l} 1 {h}) (0 1 {h})
);
blocks (hex (0 1 2 3 4 5 6 7) ({nx} 1 {nz}) simpleGrading (1 1 1));
boundary
(
    inlet {{ type patch; faces ((0 4 7 3)); }}
    outlet {{ type patch; faces ((1 2 6 5)); }}
    bed {{ type wall; faces ((0 3 2 1)); }}
    atmosphere {{ type patch; faces ((4 5 6 7)); }}
    sides {{ type empty; faces ((0 1 5 4) (3 7 6 2)); }}
);
"#
        ))
    }
}
/// Launch one foreground executable in a trusted case. The caller must wait
/// or kill and reap the child. Log creation is exclusive to preserve previous runs.
pub fn launch(program: &Path, case: &Path, log: &Path) -> io::Result<Child> {
    if !case.join("system/controlDict").is_file() {
        return Err(io::Error::other("missing system/controlDict"));
    }
    let path = fs::canonicalize(program)?;
    let output = File::create_new(log)?;
    Command::new(path)
        .current_dir(case)
        .stderr(output.try_clone()?)
        .stdout(output)
        .spawn()
}
/// Parse one scalar probe from an ASCII time series. Column zero is time.
/// Pressure units and the interpretation of p_rgh must be checked in the case.
pub fn scalar_probe(text: &str, column: usize) -> io::Result<Vec<[f64; 2]>> {
    if column == 0 {
        return Err(io::Error::other("select a value column"));
    }
    let mut values = Vec::new();
    for line in text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let read = |i| {
            line.split_whitespace()
                .nth(i)
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|v| v.is_finite())
                .ok_or_else(|| io::Error::other("missing or invalid scalar probe"))
        };
        values.push([read(0)?, read(column)?]);
    }
    Ok(values)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tank_and_probe_format() {
        let tank = Tank {
            length: 40.,
            depth: 4.,
            air: 2.,
            cells: [400, 60],
        };
        assert!(tank.mesh().unwrap().contains("(400 1 60)"));
        assert!(Tank { air: -1., ..tank }.mesh().is_err());
        assert_eq!(
            scalar_probe("# time 0 1\n0 2 3\n0.1 4 5", 2).unwrap(),
            [[0., 3.], [0.1, 5.]]
        );
        assert!(scalar_probe("1 nan", 1).is_err());
    }
}

mod standing;
pub use standing::*;
