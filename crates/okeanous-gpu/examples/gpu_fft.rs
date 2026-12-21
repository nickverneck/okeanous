use okeanous::{spectrum::*, *};
use okeanous_gpu::GpuBand;
use std::time::Instant;
use wgpu::*;
fn main() {
    let instance = Instance::default();
    let adapter =
        futures_lite::future::block_on(instance.request_adapter(&Default::default())).unwrap();
    assert!(
        adapter
            .get_downlevel_capabilities()
            .flags
            .contains(DownlevelFlags::COMPUTE_SHADERS)
    );
    println!("{}", adapter.get_info().name);
    let (device, queue) =
        futures_lite::future::block_on(adapter.request_device(&DeviceDescriptor::default()))
            .unwrap();
    for n in [64, 128, 256, 512] {
        let band = Band {
            n,
            ..Default::default()
        };
        let model = Spectral::new(Environment::default(), &[band]).unwrap();
        let gpu = GpuBand::new(&device, &model, 0).unwrap();
        let size = gpu.heights().size();
        let read = device.create_buffer(&BufferDescriptor {
            label: None,
            size,
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut timings = vec![];
        for i in 0..110 {
            let start = Instant::now();
            let mut encoder = device.create_command_encoder(&Default::default());
            gpu.encode(&queue, &mut encoder, i as f32 * 0.125);
            queue.submit([encoder.finish()]);
            device.poll(PollType::wait_indefinitely()).unwrap();
            if i >= 10 {
                timings.push(start.elapsed().as_secs_f64() * 1e6);
            }
        }
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(gpu.heights(), 0, &read, 0, size);
        queue.submit([encoder.finish()]);
        read.slice(..).map_async(MapMode::Read, |r| r.unwrap());
        device.poll(PollType::wait_indefinitely()).unwrap();
        let data = read.slice(..).get_mapped_range().unwrap();
        let t = 109. * 0.125;
        let frame = model.frame(t).unwrap();
        let mut max: f64 = 0.;
        for (i, chunk) in data.chunks_exact(4).enumerate() {
            let p = DVec2::new((i % n) as f64, (i / n) as f64) * band.length / n as f64;
            let error = (f32::from_le_bytes(chunk.try_into().unwrap()) as f64
                - frame.surface(p, t).unwrap().position.y)
                .abs();
            assert!(error.is_finite());
            max = max.max(error);
        }
        timings.sort_by(f64::total_cmp);
        println!(
            "{n}² host submit + wait us: median {:.2} p95 {:.2} p99 {:.2}, max error {max:.3e} m",
            timings[49], timings[94], timings[98]
        );
        assert!(max < 3e-5);
    }
}
