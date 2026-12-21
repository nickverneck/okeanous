//! Interactive flume. The red sphere is a free horizontal point mass coupled
//! by equal and opposite drag impulses. It has no prescribed wake geometry.
use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};
use okeanous::{DVec2, Environment, coastal::*};
const NX: usize = 160;
const NZ: usize = 96;
const DT: f64 = 1. / 30.;

#[derive(Resource)]
struct Flume {
    water: Coastal,
    p: DVec2,
    v: DVec2,
    acc: f64,
    paused: bool,
    view: u8,
}
impl Default for Flume {
    fn default() -> Self {
        let grid = Grid {
            origin: DVec2::new(-20., -12.),
            size: [NX, NZ],
            spacing: 0.25,
            edges: [Edge::Wall; 2],
        };
        let water = Coastal::new(
            grid,
            Environment {
                depth: 2.,
                ..default()
            },
            |p| {
                let bed = (-2.0_f64).max(0.125 * (p.x - 12.) + 0.22 * (p.y * 0.5).cos())
                    + 1.4 * (-((p - DVec2::new(2., -4.)).length_squared() / 7.)).exp();
                let crest = 0.65 * (-((p.x + 12. - 0.19 * p.y) / 2.).powi(2)).exp();
                let depth = (crest - bed).max(0.);
                Column {
                    bed,
                    depth,
                    discharge: DVec2::X * crest * (9.81 * depth).sqrt(),
                }
            },
        )
        .unwrap();
        Self {
            water,
            p: DVec2::new(-15., 4.),
            v: DVec2::new(5., -0.55),
            paused: false,
            view: 0,
            acc: 0.,
        }
    }
}
impl Flume {
    fn tick(&mut self) {
        // Finite mass is integrated outside the field. Split the patch over a
        // small footprint, keeping the applied impulses conservative.
        let mass = 480.;
        for x in [-0.25, 0., 0.25] {
            for z in [-0.25, 0., 0.25] {
                let impulse = self
                    .water
                    .drag(self.p + DVec2::new(x, z), self.v, 0.035, DT)
                    .unwrap();
                self.v += impulse / mass;
            }
        }
        self.p += self.v * DT;
        self.water.advance(DT).unwrap();
    }
}
pub fn run() {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Okeanous  /  Coastal flume    V fields    Space pause    R reset".into(),
            ..default()
        }),
        ..default()
    }))
    .init_resource::<Flume>()
    .add_systems(Startup, setup)
    .add_systems(Update, update);
    #[cfg(not(target_arch = "wasm32"))]
    app.add_systems(Update, super::measure);
    app.run();
}
#[derive(Component)]
struct Basin;
#[derive(Component)]
struct Body;
fn setup(
    mut c: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    f: Res<Flume>,
) {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    let mut indices = Vec::new();
    for j in 0..NZ - 1 {
        for i in 0..NX - 1 {
            let a = (j * NX + i) as u32;
            let b = a + NX as u32;
            indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    mesh.insert_indices(Indices::U32(indices));
    refresh(&mut mesh, &f);
    c.spawn((
        Basin,
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            unlit: true,
            ..default()
        })),
    ));
    c.spawn((
        Body,
        Mesh3d(meshes.add(Sphere::new(0.43))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(1., 0.21, 0.05),
            unlit: true,
            ..default()
        })),
    ));
    c.spawn((
        Camera3d::default(),
        Transform::from_xyz(-20., 28., 27.).looking_at(Vec3::new(2., 0., 0.), Vec3::Y),
        bevy::core_pipeline::tonemapping::Tonemapping::None,
        bevy::core_pipeline::tonemapping::DebandDither::Disabled,
    ));
    c.insert_resource(ClearColor(Color::srgb(0.03, 0.08, 0.11)));
}
fn refresh(mesh: &mut Mesh, f: &Flume) {
    let grid = f.water.grid();
    let mut vertices = Vec::with_capacity(NX * NZ);
    let mut colors = Vec::with_capacity(NX * NZ);
    let cells = f.water.columns();
    for (i, c) in cells.iter().enumerate() {
        let p = grid.center(i % NX, i / NX);
        let speed = c.velocity().length() as f32;
        let surface = c.elevation() as f32;
        let dry = c.depth < 0.001;
        let bed = c.bed as f32;
        let color = if f.view == 2 {
            Vec3::new(0.28, 0.19, 0.11) * (1.9 + bed * 0.8)
        } else if dry {
            Vec3::new(0.74, 0.57, 0.32) * (0.72 + bed * 0.2)
        } else if f.view == 1 {
            Vec3::new(0.03, 0.06, 0.17).lerp(Vec3::new(1., 0.42, 0.05), (speed * 0.6).min(1.))
        } else {
            let shoal = 1. - (c.depth as f32 / 2.).min(1.);
            let base =
                Vec3::new(0.005, 0.10, 0.24).lerp(Vec3::new(0.035, 0.66, 0.54), shoal * shoal);
            let gradient = if i % NX > 0 {
                surface - cells[i - 1].elevation() as f32
            } else {
                0.
            };
            let foam = (-gradient * 5. + surface.max(0.) * 0.7 + speed * 0.08).clamp(0., 1.);
            base.lerp(Vec3::splat(0.95), foam)
        };
        vertices.push([
            p.x as f32,
            if f.view == 2 { bed } else { surface },
            p.y as f32,
        ]);
        colors.push(color.extend(1.).to_array());
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vertices);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; NX * NZ]);
}
fn update(
    mut f: ResMut<Flume>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    basin: Single<&Mesh3d, With<Basin>>,
    mut sphere: Single<&mut Transform, With<Body>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    if keys.just_pressed(KeyCode::KeyR) || f.water.seconds() >= 10. {
        *f = Flume::default();
    }
    if keys.just_pressed(KeyCode::Space) {
        f.paused = !f.paused;
    }
    if keys.just_pressed(KeyCode::KeyV) {
        f.view = (f.view + 1) % 3;
    }
    if !f.paused {
        f.acc += time.delta_secs_f64().min(0.1);
    } else if keys.just_pressed(KeyCode::KeyN) {
        f.acc += DT;
    }
    let mut changed = f.is_changed() && f.paused;
    while f.acc >= DT {
        f.acc -= DT;
        f.tick();
        changed = true;
    }
    if changed {
        refresh(&mut meshes.get_mut(&basin.0).unwrap(), &f);
    }
    let h = f.water.column(f.p).unwrap().elevation();
    sphere.translation = Vec3::new(f.p.x as f32, h as f32 + 0.17, f.p.y as f32);
}
