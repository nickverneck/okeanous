//! Shared Ocean Lab desktop and immersive scene.
use bevy::prelude::*;
use okeanous::{Analytical, DVec2, Environment, OceanField, Wave};
use okeanous_bevy::{Ocean, OceanPlugin, OceanUpdate, Snapshot};

#[cfg(target_arch = "wasm32")]
fn option(key: &str) -> Option<String> {
    let options = js_sys::Reflect::get(&js_sys::global(), &"xrOptions".into()).ok()?;
    js_sys::Reflect::get(&options, &key.into())
        .ok()?
        .as_string()
}
#[cfg(not(target_arch = "wasm32"))]
fn option(key: &str) -> Option<String> {
    std::env::var(format!("OCEAN_{}", key.to_uppercase())).ok()
}
fn number(key: &str, fallback: f64, lo: f64, hi: f64) -> f64 {
    option(key)
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(fallback)
        .clamp(lo, hi)
}
#[derive(Resource)]
struct Lab {
    preset: usize,
    speed: f64,
    paused: bool,
    floats: bool,
}
fn sea(preset: usize) -> Analytical {
    let strength = [0.28, 0.8, 1.22][preset] * number("amplitude", 1., 0., 1.25);
    let angle = number("angle", 0., -360., 360.).to_radians();
    let env = Environment {
        level: -1.,
        depth: number("depth", 80., 5., 1000.),
        current: DVec2::X * number("current", 0., -5., 5.),
        ..default()
    };
    let modes = [
        (24., 0.43, 1.1, 0.),
        (13., 0.21, 2., 2.3),
        (8., 0.14, 0.65, 4.),
        (5.5, 0.087, 1.45, 1.),
        (3.2, 0.05, 2.3, 4.8),
        (2., 0.03, 0.26, 3.4),
        (1.3, 0.017, 1.9, 0.8),
        (0.84, 0.009, 1.2, 3.1),
    ];
    let waves: Vec<_> = modes
        .into_iter()
        .take(number("waves", 8., 1., 8.) as usize)
        .map(|(wavelength, a, dir, phase)| Wave {
            direction: DVec2::from_angle(dir + angle),
            wavelength,
            amplitude: a * strength,
            phase,
            chop: 0.65,
        })
        .collect();
    Analytical::new(env, &waves).unwrap()
}
pub fn run(floats: bool, diagnostic: u8) {
    start(
        floats,
        diagnostic,
        option("solver").as_deref() == Some("fft"),
    );
}
#[cfg(not(target_arch = "wasm32"))]
pub fn spectral() {
    start(true, 0, true)
}
fn start(floats: bool, diagnostic: u8, fft: bool) {
    #[cfg(target_arch = "wasm32")]
    let mut app = bevy_wxr::app(bevy_wxr::Backend::Auto);
    #[cfg(not(target_arch = "wasm32"))]
    let mut app = {
        let mut app = App::new();
        app.add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Okeanous  /  Ocean Lab".into(),
                resolution: (1280, 720).into(),
                present_mode: bevy::window::PresentMode::AutoNoVsync,
                ..default()
            }),
            ..default()
        }));
        app.add_systems(Update, measure);
        app
    };
    let preset = number("preset", 1., 0., 2.) as usize;
    let quality = match option("quality").as_deref() {
        Some("minimal") => 80.,
        Some("vr") => 144.,
        Some("balanced") => 208.,
        Some("desktop") => 256.,
        Some("high") => 384.,
        Some("research") => 512.,
        _ if fft || cfg!(target_arch = "wasm32") => 144.,
        _ => 256.,
    };
    let cells = number("cells", quality, 32., 512.) as u32;
    #[cfg(not(target_arch = "wasm32"))]
    if fft {
        let model = spectral_model(sea(preset).environment());
        app.insert_resource(Snapshot {
            field: Box::new(model.frame(0.).unwrap()),
            seconds: 0.,
        })
        .insert_resource(FftSolver(model))
        .add_systems(Update, advance.after(controls).before(follow));
    }
    app.insert_resource(Ocean {
        field: sea(preset),
        seconds: 0.,
        cells,
        diagnostic: number("view", diagnostic as f64, 0., 2.) as u8,
    })
    .insert_resource(Lab {
        preset,
        speed: number("speed", 1., 0., 8.),
        paused: false,
        floats,
    })
    .add_plugins(OceanPlugin)
    .add_systems(Startup, setup)
    .add_systems(Update, (controls, follow).chain().before(OceanUpdate))
    .run();
}
#[derive(Component)]
struct Marker(DVec2);
fn setup(
    mut c: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    lab: Res<Lab>,
) {
    #[cfg(not(target_arch = "wasm32"))]
    c.spawn((
        Camera3d::default(),
        Transform::from_xyz(0., 1.6, 0.).looking_at(Vec3::new(0., -1., -9.), Vec3::Y),
        bevy::core_pipeline::tonemapping::Tonemapping::None,
        bevy::core_pipeline::tonemapping::DebandDither::Disabled,
    ));
    c.spawn((
        DirectionalLight {
            illuminance: 14000.,
            ..default()
        },
        Transform::from_xyz(3., 6., -5.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let deck = meshes.add(Cuboid::new(2.4, 0.14, 2.4));
    c.spawn((
        Mesh3d(deck),
        MeshMaterial3d(mats.add(Color::srgb(0.21, 0.27, 0.32))),
        Transform::from_xyz(0., -0.07, 0.),
    ));
    if !lab.floats {
        return;
    }
    let marker = meshes.add(Cuboid::new(0.58, 0.68, 0.58));
    let paint = mats.add(Color::srgb(1., 0.34, 0.043));
    for (x, z) in [(-2., -5.), (1., -7.), (5., -12.), (-8., -15.), (3., 4.)] {
        c.spawn((
            Marker(DVec2::new(x, z)),
            Mesh3d(marker.clone()),
            MeshMaterial3d(paint.clone()),
        ));
    }
}
fn follow(
    o: Res<Ocean>,
    snapshot: Option<Res<Snapshot>>,
    mut markers: Query<(&Marker, &mut Transform)>,
) {
    let (field, t): (&dyn OceanField, f64) = match snapshot.as_ref() {
        Some(s) => (s.field.as_ref(), s.seconds),
        None => (&o.field, o.seconds),
    };
    for (m, mut pose) in &mut markers {
        if let Ok(s) = field.surface(m.0, t) {
            pose.translation = s.position.as_vec3();
            pose.rotation = Quat::from_rotation_arc(Vec3::Y, s.normal.as_vec3());
        }
    }
}
fn controls(
    mut o: ResMut<Ocean>,
    mut lab: ResMut<Lab>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    #[cfg(target_arch = "wasm32")] mut select: MessageReader<bevy_wxr::SelectChanged>,
) {
    use KeyCode::*;
    let cycle = keys.just_pressed(KeyP);
    #[cfg(target_arch = "wasm32")]
    let cycle = cycle || select.read().filter(|e| e.1).count() > 0;
    if cycle {
        lab.preset = (lab.preset + 1) % 3;
        o.field = sea(lab.preset);
    }
    if keys.just_pressed(KeyV) {
        o.diagnostic = (o.diagnostic + 1) % 3;
    }
    if keys.just_pressed(Space) {
        lab.paused = !lab.paused;
    }
    if keys.just_pressed(ArrowUp) {
        lab.speed = (lab.speed * 2.).min(8.);
    }
    if keys.just_pressed(ArrowDown) {
        lab.speed = (lab.speed * 0.5).max(0.125);
    }
    if !lab.paused {
        o.seconds += time.delta_secs_f64() * lab.speed;
    } else if keys.just_pressed(KeyN) {
        o.seconds += 1. / 72.;
    }
    if keys.just_pressed(KeyR) {
        o.seconds = 0.;
    }
}
#[cfg(not(target_arch = "wasm32"))]
fn measure(
    mut c: Commands,
    mut frames: Local<Vec<f64>>,
    time: Res<Time<Real>>,
    mut exit: MessageWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    if frames.len() >= 400
        || time.elapsed_secs() < 4.
        || (option("bench").is_none() && option("capture").is_none())
    {
        return;
    }
    frames.push(time.delta_secs_f64() * 1000.);
    if frames.len() == 50
        && let Some(file) = option("capture")
    {
        c.spawn(Screenshot::primary_window())
            .observe(save_to_disk(file));
    }
    if frames.len() == 400 && option("bench").is_some() {
        frames.drain(..100);
        frames.sort_by(f64::total_cmp);
        println!(
            "300 frame intervals (ms) median {:.3} p95 {:.3} p99 {:.3}",
            frames[149], frames[284], frames[296]
        );
        exit.write(AppExit::Success);
    }
}

#[cfg(not(target_arch = "wasm32"))]
use okeanous::spectrum::{Band, Spectral};
#[cfg(not(target_arch = "wasm32"))]
#[derive(Resource)]
struct FftSolver(Spectral);

#[cfg(not(target_arch = "wasm32"))]
fn spectral_model(env: Environment) -> Spectral {
    let seed = number("seed", 42., 0., 1e9) as u64;
    let n = (number("fft", 64., 32., 512.) as usize).next_power_of_two();
    let toward = DVec2::from_angle(number("angle", 75., -360., 360.).to_radians());
    let mut sea = if option("wind").is_some() {
        Band::wind_sea(toward * number("wind", 8., 5., 10.), env.gravity, seed)
    } else {
        Band {
            period: number("period", 5., 3., 8.),
            hs: number("hs", 1., 0.05, 3.),
            toward,
            seed,
            ..default()
        }
    };
    sea.n = n;
    let swell = Band {
        length: 256.,
        period: 8.,
        hs: 0.65,
        n,
        seed: seed + 1,
        toward: DVec2::from_angle(0.45),
        ..default()
    };
    Spectral::new(
        env,
        &[sea, swell][..number("cascades", 2., 1., 2.) as usize],
    )
    .expect("peak must lie within resolved frequencies")
}
#[cfg(not(target_arch = "wasm32"))]
fn advance(o: Res<Ocean>, model: Res<FftSolver>, mut snapshot: ResMut<Snapshot>) {
    let t = (o.seconds * 30.).floor() / 30.;
    if t != snapshot.seconds {
        *snapshot = Snapshot {
            field: Box::new(model.0.frame(t).unwrap()),
            seconds: t,
        };
    }
}
