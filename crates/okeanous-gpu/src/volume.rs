//! GPU-resident finite-depth columns and batched world-coordinate sampling.
use super::*;
use okeanous::OceanField;
use std::f64::consts::TAU;

struct Pass {
    pipeline: ComputePipeline,
    group: BindGroup,
}
impl Pass {
    fn encode(&self, encoder: &mut CommandEncoder, groups: [u32; 3]) {
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor::default());
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.dispatch_workgroups(groups[0], groups[1], groups[2]);
    }
}
fn stage(device: &Device, module: &ShaderModule, entry: &str, buffers: &[(u32, &Buffer)]) -> Pass {
    let pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
        label: Some(entry),
        layout: None,
        module,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    });
    let group = device.create_bind_group(&BindGroupDescriptor {
        label: Some(entry),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &buffers
            .iter()
            .map(|&(binding, b)| BindGroupEntry {
                binding,
                resource: b.as_entire_binding(),
            })
            .collect::<Vec<_>>(),
    });
    Pass { pipeline, group }
}
fn init(device: &Device, bytes: &[u8], usage: BufferUsages) -> Buffer {
    device.create_buffer_init(&util::BufferInitDescriptor {
        label: None,
        contents: bytes,
        usage,
    })
}
fn storage(device: &Device, size: u64, extra: BufferUsages) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: None,
        size,
        usage: BufferUsages::STORAGE | extra,
        mapped_at_creation: false,
    })
}
fn floats(values: impl IntoIterator<Item = f32>) -> Vec<u8> {
    values.into_iter().flat_map(f32::to_le_bytes).collect()
}

/// One volume for all cascades. Coordinates, phases and time must be local
/// enough for f32. Check the adapter's compute capability before creation.
pub struct GpuVolume {
    stages: Vec<(u32, [Pass; 2])>,
    layers: u32,
    clock: Buffer,
    field: Buffer,
    depths: Buffer,
    bands: Buffer,
    environment: Buffer,
}
impl GpuVolume {
    /// Use the same depth levels as Spectral::volume_frame. All grids and
    /// the largest intermediate transform remain allocated between steps.
    pub fn new(device: &Device, sea: &Spectral, levels: &[f64]) -> Result<Self, &'static str> {
        let e = sea.environment();
        let limits = device.limits();
        if limits.max_compute_invocations_per_workgroup < 64
            || limits.max_compute_workgroup_size_x < 64
            || limits.max_storage_buffers_per_shader_stage < 5
            || limits.max_bindings_per_bind_group < 6
        {
            return Err("insufficient compute limits");
        }
        let layers = u32::try_from(levels.len()).map_err(|_| "too many layers")?;
        if levels.first() != Some(&0.)
            || levels.last() != Some(&e.depth)
            || layers > limits.max_compute_workgroups_per_dimension
            || levels
                .windows(2)
                .any(|v| !(v[1] as f32).is_finite() || v[0] as f32 >= v[1] as f32)
        {
            return Err("invalid or unresolved depth levels");
        }
        let capacity = limits
            .max_buffer_size
            .min(limits.max_storage_buffer_binding_size);
        let mut total = 0_u64;
        let mut largest = 0;
        let mut descriptors = vec![];
        let mut plans = vec![];
        while let Some((band, bins)) = sea.component(plans.len()) {
            let n = band.n as u32;
            let nodes = u64::from(n * n) * u64::from(layers);
            let scale = (band.n as f64 / band.length) as f32;
            if n > limits.max_compute_workgroups_per_dimension
                || n * 8 > limits.max_compute_workgroup_storage_size
                || total + nodes > (capacity / 32).min(u64::from(u32::MAX) / 4)
                || !scale.is_finite()
                || scale <= 0.
            {
                return Err("spectral grid exceeds device limits");
            }
            descriptors.extend((total as u32).to_le_bytes());
            descriptors.extend(n.to_le_bytes());
            descriptors.extend(scale.to_le_bytes());
            plans.push((band, bins, total));
            total += nodes;
            largest = largest.max(nodes);
        }
        let depths = init(
            device,
            &floats(levels.iter().map(|&d| d as f32)),
            BufferUsages::STORAGE,
        );
        let bands = init(device, &descriptors, BufferUsages::STORAGE);
        let environment = init(
            device,
            &floats([
                e.current.x as f32,
                e.current.y as f32,
                e.level as f32,
                (e.density * e.gravity) as f32,
            ]),
            BufferUsages::UNIFORM,
        );
        let clock = init(
            device,
            &[0; 16],
            BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        );
        let field = storage(device, total * 32, BufferUsages::COPY_SRC);
        let scratch = storage(device, largest * 32, BufferUsages::empty());
        let mut stages = vec![];
        for (band, bins, offset) in plans {
            let n = band.n as u32;
            let code = concat!(include_str!("inverse.wgsl"), include_str!("column.wgsl"))
                .replace("GRID_SIZE", &format!("{n}u"))
                .replace("GRID_BITS", &format!("{}u", n.ilog2()))
                .replace("BAND_OFFSET", &format!("{offset}u"))
                .replace("BAND_DK", &format!("{:e}", TAU / band.length));
            let module = device.create_shader_module(ShaderModuleDescriptor {
                label: Some("spectral column"),
                source: ShaderSource::Wgsl(code.into()),
            });
            let mut data = vec![0; band.n * band.n * 16];
            for b in bins {
                let start = 16 * b.index;
                let w = e.dispersion(b.wavevector.length()).0;
                for (dest, value) in data[start..start + 16]
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip([(2. * b.variance).sqrt(), b.phase, b.omega, w])
                {
                    *dest = (value as f32).to_le_bytes();
                }
            }
            let modes = init(device, &data, BufferUsages::STORAGE);
            stages.push((
                n,
                [
                    stage(
                        device,
                        &module,
                        "rows",
                        &[(0, &modes), (1, &scratch), (3, &clock), (4, &depths)],
                    ),
                    stage(device, &module, "columns", &[(1, &scratch), (2, &field)]),
                ],
            ));
        }
        Ok(Self {
            stages,
            layers,
            clock,
            field,
            depths,
            bands,
            environment,
        })
    }
    /// Submit before the next clock write. Encode once, then run any number
    /// of probe batches or downstream GPU consumers before updating again.
    pub fn encode(&self, queue: &Queue, encoder: &mut CommandEncoder, seconds: f32) {
        queue.write_buffer(&self.clock, 0, &seconds.to_le_bytes());
        for (n, stages) in &self.stages {
            for pass in stages {
                pass.encode(encoder, [*n, 4, self.layers]);
            }
        }
    }
    /// Packed vec4 pairs (orbital velocity, wave head) and (acceleration, 0).
    /// Cascade-major, then layer, Z, X. Top layer wave head is elevation offset.
    pub fn field(&self) -> &Buffer {
        &self.field
    }

    /// Allocate a fixed-size query batch bound to this volume.
    pub fn probes(&self, device: &Device, count: u32) -> Result<GpuProbes, &'static str> {
        let limits = device.limits();
        if count == 0
            || count.div_ceil(64) > limits.max_compute_workgroups_per_dimension
            || u64::from(count) * 64
                > limits
                    .max_storage_buffer_binding_size
                    .min(limits.max_buffer_size)
        {
            return Err("unsupported probe count");
        }
        let positions = storage(device, u64::from(count) * 16, BufferUsages::COPY_DST);
        let results = storage(device, u64::from(count) * 64, BufferUsages::COPY_SRC);
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("volume queries"),
            source: ShaderSource::Wgsl(include_str!("probe.wgsl").into()),
        });
        let pass = stage(
            device,
            &module,
            "sample_column",
            &[
                (0, &self.field),
                (1, &self.bands),
                (2, &self.depths),
                (3, &positions),
                (4, &results),
                (5, &self.environment),
            ],
        );
        Ok(GpuProbes {
            positions,
            results,
            count,
            pass,
        })
    }
}

/// Reusable device-local storage for positions and samples.
pub struct GpuProbes {
    positions: Buffer,
    results: Buffer,
    count: u32,
    pass: Pass,
}
impl GpuProbes {
    /// Write one vec4 (world X,Y,Z,unused) per query via the queue or a compute pass.
    pub fn positions(&self) -> &Buffer {
        &self.positions
    }
    /// Four vec4s per sample. Normal and height, velocity and gauge Pa,
    /// acceleration and wave Pa, then (status,0,0,0). Status 1 is wet, 0 dry,
    /// −1 an invalid column. Only normal and height are valid outside water.
    pub fn results(&self) -> &Buffer {
        &self.results
    }
    pub fn encode(&self, encoder: &mut CommandEncoder) {
        self.pass.encode(encoder, [self.count.div_ceil(64), 1, 1]);
    }
}
