#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::io::Result<()> {
    use okeanous::openfoam::*;
    use std::{fs, io, path::Path};
    let path = std::env::args().nth(1).expect("provide a new directory");
    let root = Path::new(&path);
    let mut wave = StandingWave::default();
    let scale = match std::env::args().nth(2).as_deref() {
        None | Some("regular") => 1.,
        Some("fine") => {
            wave.tank.cells = [160, 60];
            1.
        }
        Some("half-step") => 0.5,
        _ => return Err(io::Error::other("expected regular, half-step or fine")),
    };
    wave.generate_with_step_scale(root, scale)?;
    let exe = discover();
    for (name, bin) in [
        ("blockMesh", exe.block_mesh),
        (
            "checkMesh",
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
                .map(|p| p.join("checkMesh"))
                .find(|p| p.is_file()),
        ),
        ("interFoam", exe.inter_foam),
    ] {
        let log = root.join(format!("log.{name}"));
        let status = launch(
            &bin.ok_or_else(|| io::Error::other(format!("missing {name}")))?,
            root,
            &log,
        )?
        .wait()?;
        let text = fs::read_to_string(log)?;
        if !status.success() || (name == "checkMesh" && !text.contains("Mesh OK")) {
            return Err(io::Error::other(format!("{name} failed")));
        }
        if name == "interFoam" {
            eprintln!("{:?}", Progress::parse(&text));
        }
    }
    export_gauge(root, &mut fs::File::create_new(root.join("gauge.csv"))?)?;
    wave.comparison(
        root,
        &mut fs::File::create_new(root.join("comparison.csv"))?,
    )
}
#[cfg(target_arch = "wasm32")]
fn main() {}
