#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::io::Result<()> {
    use okeanous::openfoam::*;
    eprintln!("{:#?}", discover());
    let tank = Tank {
        length: 40.,
        depth: 4.,
        air: 2.,
        cells: [400, 60],
    };
    print!("{}", tank.mesh()?);
    Ok(())
}
#[cfg(target_arch = "wasm32")]
fn main() {}
