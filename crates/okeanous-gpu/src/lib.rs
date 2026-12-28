//! Optional wgpu inverse FFT for individual directional spectral components.
//! No presentation, waiting or CPU transfers of results are required.
use okeanous::spectrum::Spectral;
use wgpu::{util::DeviceExt, *};

mod volume;
pub use volume::{GpuProbes, GpuVolume};

/// Persistent device resources for one periodic band. Create one per cascade.
pub struct GpuBand {
    n: u32,
    clock: Buffer,
    output: Buffer,
    stages: [(ComputePipeline, BindGroup); 2],
}
impl GpuBand {
    /// Check the adapter's downlevel compute flag as well when selecting the device.
    pub fn new(device: &Device, sea: &Spectral, index: usize) -> Result<Self, &'static str> {
        let (band, bins) = sea.component(index).ok_or("missing cascade")?;
        let n = band.n as u32;
        let limits = device.limits();
        if limits.max_compute_invocations_per_workgroup < 64
            || limits.max_compute_workgroup_size_x < 64
            || limits.max_compute_workgroup_storage_size < 8 * n
            || limits.max_storage_buffers_per_shader_stage < 2
            || limits.max_storage_buffer_binding_size < u64::from(16 * n * n)
            || limits.max_compute_workgroups_per_dimension < n
        {
            return Err("insufficient device limits");
        }
        let code = concat!(include_str!("inverse.wgsl"), include_str!("transform.wgsl"))
            .replace("GRID_SIZE", &format!("{n}u"))
            .replace("GRID_BITS", &format!("{}u", n.ilog2()));
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("ocean FFT"),
            source: ShaderSource::Wgsl(code.into()),
        });
        let mut data = vec![0u8; band.n * band.n * 16];
        for b in bins {
            for (i, v) in [(2. * b.variance).sqrt(), b.phase, b.omega]
                .into_iter()
                .enumerate()
            {
                let j = b.index * 16 + 4 * i;
                data[j..j + 4].copy_from_slice(&(v as f32).to_le_bytes());
            }
        }
        let modes = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("wave spectrum"),
            contents: &data,
            usage: BufferUsages::STORAGE,
        });
        let buffer = |size, usage| {
            device.create_buffer(&BufferDescriptor {
                label: None,
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let count = u64::from(n) * u64::from(n);
        let temporary = buffer(count * 8, BufferUsages::STORAGE);
        let output = buffer(count * 4, BufferUsages::STORAGE | BufferUsages::COPY_SRC);
        let clock = buffer(16, BufferUsages::UNIFORM | BufferUsages::COPY_DST);
        let stage = |name: &str, bindings: &[(u32, &Buffer)]| {
            let pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(name),
                layout: None,
                module: &module,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            });
            let group = device.create_bind_group(&BindGroupDescriptor {
                label: Some(name),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &bindings
                    .iter()
                    .map(|&(binding, b)| BindGroupEntry {
                        binding,
                        resource: b.as_entire_binding(),
                    })
                    .collect::<Vec<_>>(),
            });
            (pipeline, group)
        };
        let stages = [
            stage("rows", &[(0, &modes), (1, &temporary), (3, &clock)]),
            stage("columns", &[(1, &temporary), (2, &output)]),
        ];
        Ok(Self {
            n,
            clock,
            output,
            stages,
        })
    }
    /// Encode once per simulation tick, then submit before the next clock update.
    pub fn encode(&self, queue: &Queue, encoder: &mut CommandEncoder, seconds: f32) {
        queue.write_buffer(&self.clock, 0, &seconds.to_le_bytes());
        for (pipeline, group) in &self.stages {
            let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor::default());
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(self.n, 1, 1);
        }
    }
    /// Row-major f32 elevation offsets, X fastest. The buffer stays on the GPU.
    pub fn heights(&self) -> &Buffer {
        &self.output
    }
}
