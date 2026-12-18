//! Bevy forward renderer. Insert an [Ocean] before startup and add [OceanPlugin].
//! Advance time and change parameters before [OceanUpdate].
use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    mesh::Indices,
    prelude::*,
    render::render_resource::{AsBindGroup, PrimitiveTopology, ShaderType},
    shader::ShaderRef,
};
use okeanous::{Analytical, DVec2, OceanField};

pub const MAX_WAVES: usize = 12;
#[derive(Resource)]
pub struct Ocean {
    pub field: Analytical,
    pub seconds: f64,
    /// Number of grid cells along one side, fixed at startup.
    pub cells: u32,
    /// 0 shaded, 1 normals, 2 elevation.
    pub diagnostic: u8,
}
#[derive(SystemSet, Hash, PartialEq, Eq, Debug, Clone)]
pub struct OceanUpdate;
pub struct OceanPlugin;
impl Plugin for OceanPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "water.wesl");
        app.add_plugins(MaterialPlugin::<Water>::default())
            .add_systems(Startup, setup)
            .add_systems(Update, update.in_set(OceanUpdate));
    }
}

#[derive(ShaderType, Debug, Clone, Default)]
struct Parameters {
    info: Vec4,
    waves: [Vec4; MAX_WAVES],
    shape: [Vec4; MAX_WAVES],
}
impl Parameters {
    fn from_ocean(o: &Ocean, origin: DVec2) -> Self {
        let env = o.field.environment();
        let mut params = Self::default();
        let waves = o.field.modes();
        assert!(waves.len() <= MAX_WAVES);
        params.info = Vec4::new(
            waves.len() as f32,
            env.level as f32,
            o.diagnostic as f32,
            o.seconds.rem_euclid(4096.) as f32,
        );
        for (i, m) in waves.iter().enumerate() {
            // Keep the large phase accumulation in f64 outside the vertex stage.
            let phase = (m.phase + m.k * m.direction.dot(origin - env.current * o.seconds)
                - m.omega * o.seconds)
                .rem_euclid(std::f64::consts::TAU);
            params.waves[i] = Vec4::new(
                m.direction.x as f32,
                m.direction.y as f32,
                m.k as f32,
                phase as f32,
            );
            params.shape[i] = Vec4::new(m.amplitude as f32, m.radius as f32, 0., 0.);
        }
        params
    }
}
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct Water {
    #[uniform(0)]
    params: Parameters,
}
impl Material for Water {
    fn vertex_shader() -> ShaderRef {
        "embedded://okeanous_bevy/water.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        Self::vertex_shader()
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}
#[derive(Component)]
struct Sheet;
#[derive(Component)]
struct Sky;
fn grid(n: u32) -> Mesh {
    assert!((16..=1024).contains(&n));
    let mut p = Vec::new();
    let mut indices = Vec::new();
    let axis = |x: u32| {
        let u = 2. * x as f32 / n as f32 - 1.;
        10. * u + 40. * u.powi(3) + 350. * u.powi(11)
    };
    for z in 0..=n {
        for x in 0..=n {
            p.push([axis(x), 0., axis(z)]);
            if x < n && z < n {
                let a = z * (n + 1) + x;
                let b = a + n + 1;
                indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; p.len()]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, p);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}
fn setup(
    mut c: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<Water>>,
    o: Res<Ocean>,
) {
    c.spawn((
        Sheet,
        Mesh3d(meshes.add(grid(o.cells))),
        MeshMaterial3d(mats.add(Water {
            params: Parameters::from_ocean(&o, DVec2::ZERO),
        })),
    ));
    let sphere = Sphere::new(700.)
        .mesh()
        .uv(32, 16)
        .with_inverted_winding()
        .unwrap();
    c.spawn((
        Sky,
        Mesh3d(meshes.add(sphere)),
        MeshMaterial3d(mats.add(Water {
            params: Parameters {
                info: -Vec4::X,
                ..default()
            },
        })),
    ));
}
fn update(
    o: Res<Ocean>,
    mut mats: ResMut<Assets<Water>>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut parts: Query<
        (&MeshMaterial3d<Water>, &mut Transform, Has<Sheet>),
        Or<(With<Sheet>, With<Sky>)>,
    >,
) {
    let mut center = Vec3::ZERO;
    let mut count = 0;
    for (cam, pose) in &cameras {
        if cam.is_active {
            center += pose.translation();
            count += 1;
        }
    }
    center /= count.max(1) as f32;
    for (mat, mut pose, sheet) in &mut parts {
        if sheet {
            let origin = (center.xz() / 2.).round() * 2.;
            pose.translation = Vec3::new(origin.x, 0., origin.y);
            let mut water = mats.get_mut(&mat.0).unwrap();
            water.params = Parameters::from_ocean(&o, origin.as_dvec2());
        } else {
            pose.translation = center;
        }
    }
}
