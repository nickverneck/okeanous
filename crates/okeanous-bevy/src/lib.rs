//! Bevy forward renderer. Insert an [Ocean] before startup and add [OceanPlugin].
//! Advance time and change parameters before [OceanUpdate].
use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    mesh::{Indices, MeshVertexBufferLayoutRef},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, PrimitiveTopology, RenderPipelineDescriptor, ShaderType,
        SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
use okeanous::{Analytical, DVec2, OceanField};

pub const MAX_WAVES: usize = 12;
/// Optional CPU snapshot. Replaces analytical displacement for rendering and
/// should also be used for physics at the indicated time.
#[derive(Resource)]
pub struct Snapshot {
    pub field: Box<dyn OceanField>,
    pub seconds: f64,
}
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
            if o.cells <= 80 || waves.is_empty() {
                -1.
            } else {
                o.seconds.rem_euclid(4096.) as f32
            },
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
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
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
        Mesh3d(meshes.add(sphere)),
        MeshMaterial3d(mats.add(Water {
            params: Parameters {
                info: -Vec4::X,
                ..default()
            },
        })),
    ));
}
#[derive(Default)]
struct GridCache {
    origin: Option<Vec2>,
    labels: Vec<DVec2>,
}
fn update(
    o: Res<Ocean>,
    mut mats: ResMut<Assets<Water>>,
    mut meshes: ResMut<Assets<Mesh>>,
    snapshot: Option<Res<Snapshot>>,
    mut cache: Local<GridCache>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut parts: Query<(&MeshMaterial3d<Water>, &Mesh3d, &mut Transform, Has<Sheet>)>,
) {
    let GridCache {
        origin: previous,
        labels,
    } = &mut *cache;
    let mut center = Vec3::ZERO;
    let mut count = 0;
    for (cam, pose) in &cameras {
        if cam.is_active {
            center += pose.translation();
            count += 1;
        }
    }
    center /= count.max(1) as f32;
    let (field, seconds): (&dyn OceanField, f64) = match snapshot.as_ref() {
        Some(s) => (s.field.as_ref(), s.seconds),
        None => (&o.field, o.seconds),
    };
    let env = field.environment();
    let line = field
        .surface(center.xz().as_dvec2(), seconds)
        .map_or(env.level, |s| s.position.y) as f32;
    for (mat, mesh, mut pose, sheet) in &mut parts {
        let mut water = mats.get_mut(&mat.0).unwrap();
        if sheet {
            let origin = (center.xz() / 2.).round() * 2.;
            pose.translation = Vec3::new(origin.x, 0., origin.y);

            if let Some(snapshot) = snapshot.as_ref() {
                let level = snapshot.field.environment().level;
                water.params.info = Vec4::new(
                    0.,
                    level as f32,
                    o.diagnostic as f32,
                    snapshot.seconds as f32,
                );
                if snapshot.is_changed() || *previous != Some(origin) {
                    let mut grid = meshes.get_mut(&mesh.0).unwrap();
                    use bevy::mesh::VertexAttributeValues::Float32x3;
                    let Some(Float32x3(mut normals)) =
                        grid.remove_attribute(Mesh::ATTRIBUTE_NORMAL)
                    else {
                        unreachable!()
                    };
                    let Some(Float32x3(positions)) = grid.attribute_mut(Mesh::ATTRIBUTE_POSITION)
                    else {
                        unreachable!()
                    };
                    if labels.is_empty() {
                        labels.extend(
                            positions
                                .iter()
                                .map(|p| DVec2::new(p[0] as f64, p[2] as f64)),
                        );
                    }
                    // Retain the original labels across ticks and origin snaps.
                    // Horizontal displacement must never accumulate in the mesh.
                    let base = origin.as_dvec2();
                    for ((point, normal), label) in
                        positions.iter_mut().zip(&mut normals).zip(labels.iter())
                    {
                        let s = snapshot
                            .field
                            .parametric_surface(base + *label, snapshot.seconds)
                            .expect("snapshot must cover grid");
                        *point = [
                            (s.position.x - base.x) as f32,
                            (s.position.y - level) as f32,
                            (s.position.z - base.y) as f32,
                        ];
                        *normal = s.normal.as_vec3().to_array();
                    }
                    grid.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
                    *previous = Some(origin);
                }
            } else {
                if previous.take().is_some() {
                    *meshes.get_mut(&mesh.0).unwrap() = grid(o.cells);
                }
                water.params = Parameters::from_ocean(&o, origin.as_dvec2());
            }
        } else {
            pose.translation = center;
            water.params.info.w = seconds.rem_euclid(4096.) as f32;
        }
        // Unused lanes of the first shape hold the waterline and bed for both eyes.
        water.params.shape[0].z = line;
        water.params.shape[0].w = (env.level - env.depth) as f32;
    }
}

#[test]
fn packed_parameters() {
    use okeanous::{Environment, Wave};
    let env = Environment {
        current: DVec2::new(1., -0.4),
        level: -1.,
        ..default()
    };
    let modes: Vec<_> = (0..8)
        .map(|i| {
            let u = i as f64;
            Wave {
                direction: DVec2::from_angle(1.3 * u),
                amplitude: 0.09,
                wavelength: 3. + u,
                phase: u,
                chop: 0.55,
            }
        })
        .collect();
    let ocean = Ocean {
        field: Analytical::new(env, &modes).unwrap(),
        seconds: 12003.1,
        cells: 144,
        diagnostic: 0,
    };
    let origin = DVec2::new(504., -378.);
    let params = Parameters::from_ocean(&ocean, origin);
    let mut data = Vec::new();
    for v in std::iter::once(params.info)
        .chain(params.waves)
        .chain(params.shape)
    {
        data.extend(v.to_array());
    }
    for i in 0..256 {
        let xz = DVec2::new((i % 16) as f64 - 8., (i / 16) as f64 - 8.);
        let s = ocean
            .field
            .forward(origin + xz - env.current * ocean.seconds, ocean.seconds);
        let local = s.position - okeanous::DVec3::new(origin.x, 0., origin.y);
        let mut p = Vec3::new(xz.x as f32, params.info.y, xz.y as f32);
        for j in 0..modes.len() {
            let m = params.waves[j];
            let (sin, cos) = (m.z * m.xy().dot(xz.as_vec2()) + m.w).sin_cos();
            p += Vec3::new(m.x, 0., m.y) * params.shape[j].y * cos
                + Vec3::Y * params.shape[j].x * sin;
        }
        assert!(p.distance(local.as_vec3()) < 5e-6);
        data.extend(local.as_vec3().to_array());
        data.extend(s.normal.as_vec3().to_array());
    }
    if let Some(path) = std::env::var_os("OCEAN_FIXTURE") {
        std::fs::write(
            path,
            data.iter()
                .flat_map(|v| v.to_le_bytes())
                .collect::<Vec<_>>(),
        )
        .unwrap();
    }
}

#[test]
fn displaced_triangle_registration() {
    use okeanous::{Environment, Wave};
    let modes: Vec<_> = [
        (24., 0.43, 1.1, 0.),
        (13., 0.21, 2., 2.3),
        (8., 0.14, 0.65, 4.),
        (5.5, 0.087, 1.45, 1.),
        (3.2, 0.05, 2.3, 4.8),
        (2., 0.03, 0.26, 3.4),
        (1.3, 0.017, 1.9, 0.8),
        (0.84, 0.009, 1.2, 3.1),
    ]
    .map(|(wavelength, a, dir, phase)| Wave {
        direction: DVec2::from_angle(dir),
        wavelength,
        amplitude: a * 0.8,
        phase,
        chop: 0.65,
    })
    .into();
    let field = Analytical::new(Environment::default(), &modes).unwrap();
    let mut previous = f64::INFINITY;
    for n in [80, 144, 256] {
        let mesh = grid(n);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!()
        };
        let Some(Indices::U32(indices)) = mesh.indices() else {
            panic!()
        };
        let mut errors = Vec::new();
        for origin in [DVec2::ZERO, 2. * DVec2::X] {
            for tri in indices.as_chunks::<3>().0 {
                let q = |i: usize| {
                    let v = p[tri[i] as usize];
                    DVec2::new(v[0] as f64, v[2] as f64) + origin
                };
                if q(0).length() > 8. {
                    continue;
                }
                for t in [0., 1.7, 8.4] {
                    let center = (field.forward(q(0), t).position
                        + field.forward(q(1), t).position
                        + field.forward(q(2), t).position)
                        / 3.;
                    let sample = field.surface(DVec2::new(center.x, center.z), t).unwrap();
                    errors.push((sample.position.y - center.y).abs());
                }
            }
        }
        errors.sort_unstable_by(f64::total_cmp);
        let p95 = errors[errors.len() * 95 / 100];
        eprintln!(
            "{n} cells: {} samples, p95 {p95:.6} m, max {:.6} m",
            errors.len(),
            errors.last().unwrap()
        );
        assert!(p95 < previous && p95 < 0.04);
        previous = p95;
    }
}
