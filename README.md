# Okeanous

A Rust 2024 SDK for headless ocean simulation, fluid queries and visualization. The core runs independently of Bevy. [Engine guide](docs/engine.md) · [Coastal coupling](docs/surf.md) · [Numerical checks](docs/validation.md) · [Performance](docs/performance.md)

![Wave pressure and two interacting wakes](validation/engine.png)

## Run the engine

```sh
./dev engine-test
./dev volume bench
./dev datasets target/first-run
./dev surf > target/surf.csv
```

The spectral field provides finite-depth orbital velocity, fluid acceleration, wave pressure and gauge pressure. Choose a direct sum for sparse reference probes or rolling FFT layers for repeated batches. The coastal solver evolves wakes under moving pressure loads. Both expose `OceanField`. The datasets command writes two CSV files and a manifest to a fresh directory.

Use [Stokes2](docs/wave-models.md#second-order-stokes-waves) for a weakly nonlinear regular wave. The [surf experiment](docs/surf.md) drives a local shallow-water grid from offshore spectral waves. It compares four beach resolutions with optional breaking and exports the 0.10 m grid. Breaking loss and shoreline position remain sensitive to grid spacing.

Optional checks include `./dev gpu-volume` on a compute adapter, `./dev naval-check` with a sibling Naval SDK, and `./dev tank-study target/tanks` with [OpenFOAM](docs/openfoam.md). See [API changes](docs/engine.md#api-compatibility) when upgrading callers.

## Run the visualization examples

The workspace pins stable Rust 1.100.1. Native Linux builds require X11, graphics drivers and a working Vulkan adapter for the tested path. Run from the repository root.

```sh
cargo test --workspace
cargo run --example analytical_ocean
cargo run --example spectral_ocean
cargo run --example floating_objects
cargo run --example ocean_sampling
cargo run --release --example underwater_environment
cargo run --release --example coastal_environment
cargo run --release -p ocean-lab
```

Close each window before starting the next one. Prefer release builds for measurements. In Ocean Lab press **F** to switch between Gerstner and FFT, **V** for normal and elevation views, **Space** to pause, **N** to advance, and **R** to reset time.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
npm ci --prefix web
./dev package
./dev serve
```

Try [Ocean Lab](http://127.0.0.1:8042/lab.html), [desktop](http://127.0.0.1:8042/) or [Quest 3 emulation](http://127.0.0.1:8042/?iwer). Run `./dev lan` separately for [headset HTTPS](https://192.168.50.56:8444/) on this LAN. Follow the [certificate and hardware instructions](docs/xr-integration.md) first. The headset archive is generated locally and excluded from Git.

## Compare solvers

[Ocean Lab](http://127.0.0.1:8042/lab.html) overlays the analytical and FFT transects. Switch the lower plot between measured buoy data, the shallow-water solver and two OpenFOAM grids. Replay JSON and CSV exports stay local.

![Ocean Lab with live instruments and measured wave data](benchmarks/desktop/lab.png)

```sh
./dev validate
./dev gpu
./dev buoy
./dev tank
HEADED=1 ./dev lab-test
```

The GPU command requires a compute adapter. The browser test needs the development server. The two CSV comparisons run offline from checked-in records. To reproduce the solver runs see [OpenFOAM](docs/openfoam.md). The [coastal model](docs/numerical-methods.md) supports wetting and drying, conservative disturbances and a separate refracting-wave transect.

## Use the library

From a sibling project add the local dependency below. The engine-independent package requires only glam by default. Add `features = ["spectrum"]` for RustFFT.

```toml
[dependencies]
okeanous = { path = "../okeanous/crates/okeanous" }
```

```rust
use okeanous::{Analytical, DVec2, Environment, OceanField, Wave};

fn main() {
    let wave = Wave {
        direction: DVec2::X, wavelength: 12., amplitude: 0.3,
        phase: 0., chop: 0.7,
    };
    let field = Analytical::new(Environment::default(), &[wave]).unwrap();
    let s = field.surface(DVec2::new(3., 1.), 2.).unwrap();
    println!("Height {} m, normal {:?}", s.position.y, s.normal);
}
```

Generate local API docs with `cargo doc --workspace --all-features --no-deps`. No published crate or remote branch is needed.

## Guide

- [Setup and controls](docs/getting-started.md) · [Architecture](docs/architecture.md) · [Ownership](docs/scope.md)
- [Conventions](docs/physics.md) · [Wave models](docs/wave-models.md) · [Spectral ocean](docs/spectral-ocean.md) · [Numerics](docs/numerical-methods.md)
- [Rendering](docs/rendering.md) · [Bevy](docs/bevy-integration.md) · [XR](docs/xr-integration.md) · [Naval interfaces](docs/naval-integration.md)
- [Validation](docs/validation.md) · [Performance](docs/performance.md) · [OpenFOAM](docs/openfoam.md) · [Limitations](docs/limitations.md) · [Roadmap](docs/roadmap.md)

New Rust components use MIT OR Apache-2.0. See [third-party notices](NOTICE.md).
