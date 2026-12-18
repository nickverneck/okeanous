# Bevy integration

The pinned stack is Bevy 0.20.1 and wgpu 30.0.2 with Rust 1.100.1. The executable below uses the Linux native configuration. Place these dependencies in a sibling application's manifest.

```toml
[dependencies]
okeanous = { path = "../okeanous/crates/okeanous" }
okeanous-bevy = { path = "../okeanous/crates/okeanous-bevy" }
bevy = { version = "=0.20.1", default-features = false, features = ["bevy_pbr","png","bevy_gltf","bevy_winit","x11","multi_threaded"] }
```

```rust
use bevy::prelude::*;
use okeanous::{Analytical, DVec2, Environment, Wave};
use okeanous_bevy::{Ocean, OceanPlugin, OceanUpdate};

fn main() {
    let wave = Wave { direction: DVec2::Y, wavelength: 9.,
        amplitude: 0.35, phase: 0., chop: 0.8 };
    let ocean = Ocean {
        field: Analytical::new(Environment::default(), &[wave]).unwrap(),
        seconds: 0., cells: 144, diagnostic: 0,
    };
    App::new().add_plugins(DefaultPlugins)
        .insert_resource(ocean).add_plugins(OceanPlugin)
        .add_systems(Startup, camera)
        .add_systems(Update, tick.before(OceanUpdate))
        .run();
}
fn camera(mut commands: Commands) {
    commands.spawn((Camera3d::default(),
        Transform::from_xyz(0., 2., 0.).looking_at(Vec3::new(0., 0., -8.), Vec3::Y)));
}
fn tick(mut ocean: ResMut<Ocean>, time: Res<Time>) {
    ocean.seconds += time.delta_secs_f64();
}
```

The plugin embeds its shaders. Supply 16–1024 grid cells and up to 12 analytical modes. The application owns invalid-configuration handling. Run clock changes, frame publication and object followers in that order before OceanUpdate. The marker system in [Ocean Lab](../apps/ocean-lab/src/lib.rs) shows how to select the active field. When inserting a Snapshot its field must cover all grid vertices at its timestamp. Remove it to resume analytical rendering.

For WebXR let `bevy_wxr::app(Backend::Auto)` create and control the cameras. Never add the example camera or another frame loop to that host. See [Ocean XR](xr-integration.md).
