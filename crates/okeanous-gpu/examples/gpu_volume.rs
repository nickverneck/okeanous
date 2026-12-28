use okeanous::{spectrum::*, *};
use okeanous_gpu::GpuVolume;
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
    let env = Environment {
        depth: 24.,
        current: DVec2::new(0.35, -0.1),
        ..Default::default()
    };
    let model = Spectral::new(
        env,
        &[
            Band::default(),
            Band {
                hs: 0.65,
                period: 8.,
                length: 256.,
                toward: DVec2::X,
                seed: 43,
                ..Default::default()
            },
        ],
    )
    .unwrap();
    let depths = [0., 0.25, 0.5, 1., 2., 4., 8., 16., 24.];
    run(&device, &queue, &model, &depths, 4096, true);
    let waves = [DVec2::X, DVec2::NEG_X].map(|direction| Wave {
        direction,
        phase: std::f64::consts::FRAC_PI_2,
        amplitude: 0.025,
        wavelength: 16.,
        chop: 0.,
    });
    let tank = Spectral::prescribed(
        Environment {
            depth: 1.,
            level: 1.,
            ..Default::default()
        },
        8,
        16.,
        &waves,
    )
    .unwrap();
    run(
        &device,
        &queue,
        &tank,
        &[0., 0.25, 0.5, 0.75, 1.],
        131,
        false,
    );
}
fn run(device: &Device, queue: &Queue, model: &Spectral, depths: &[f64], count: u32, timed: bool) {
    let gpu = GpuVolume::new(device, model, depths).unwrap();
    let probes = gpu.probes(device, count).unwrap();
    let env = model.environment();
    let points: Vec<_> = (0..count)
        .map(|i| {
            let y = match i % 19 {
                0 => env.level + 5.,
                1 => env.level - env.depth,
                2 => env.level - env.depth - 1.,
                j => env.level - env.depth * j as f64 / 20.,
            };
            DVec3::new((i % 64) as f64 - 32.125, y, (i / 64) as f64 - 31.75).as_vec3()
        })
        .collect();
    let bytes: Vec<_> = points
        .iter()
        .flat_map(|p| p.extend(0.).to_array())
        .flat_map(f32::to_le_bytes)
        .collect();
    queue.write_buffer(probes.positions(), 0, &bytes);
    let read = device.create_buffer(&BufferDescriptor {
        label: None,
        size: probes.results().size(),
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    if timed {
        let mut times = vec![];
        for i in 0..110 {
            let start = Instant::now();
            let mut encoder = device.create_command_encoder(&Default::default());
            gpu.encode(queue, &mut encoder, i as f32 / 30.);
            probes.encode(&mut encoder);
            queue.submit([encoder.finish()]);
            device.poll(PollType::wait_indefinitely()).unwrap();
            if i >= 10 {
                times.push(start.elapsed().as_secs_f64() * 1e6);
            }
        }
        times.sort_by(f64::total_cmp);
        println!(
            "2 x 64², 9 layers + {count} probes, encode/submit/wait us: median {:.3} p95 {:.3} p99 {:.3}",
            times[49], times[94], times[98]
        );
    }
    let mut max = [0.0_f64; 6];
    for t in [0., 0.625, 13.625] {
        let mut encoder = device.create_command_encoder(&Default::default());
        gpu.encode(queue, &mut encoder, t);
        probes.encode(&mut encoder);
        encoder.copy_buffer_to_buffer(probes.results(), 0, &read, 0, read.size());
        queue.submit([encoder.finish()]);
        read.slice(..).map_async(MapMode::Read, |s| s.unwrap());
        device.poll(PollType::wait_indefinitely()).unwrap();
        let frame = model.volume_frame(t as f64, depths).unwrap();
        let data = read.slice(..).get_mapped_range().unwrap();
        for (p, chunk) in points.iter().zip(data.as_chunks::<64>().0) {
            let v = chunk.as_chunks::<4>().0;
            let get = |i: usize| f32::from_le_bytes(v[i]) as f64;
            let vec3 = |i| DVec3::new(get(i), get(i + 1), get(i + 2));
            let s = frame.sample(p.as_dvec3(), t as f64).unwrap();
            assert_eq!(get(12), if s.wet { 1. } else { 0. });
            let errors = [
                (s.surface.position.y - get(3)).abs(),
                s.surface.normal.distance(vec3(0)),
                s.fluid_velocity.unwrap_or_default().distance(vec3(4)),
                s.fluid_acceleration.unwrap_or_default().distance(vec3(8)),
                (s.gauge_pa.unwrap_or_default() - get(7)).abs(),
                (s.wave_pressure_pa.unwrap_or_default() - get(11)).abs(),
            ];
            for (m, e) in max.iter_mut().zip(errors) {
                assert!(e.is_finite());
                *m = m.max(e);
            }
        }
        drop(data);
        read.unmap();
    }
    println!(
        "{count} probes x 3 times: max height, normal, velocity, acceleration, gauge, wave errors (SI) {max:?}"
    );
    for (e, tol) in max.into_iter().zip([2e-5, 2e-5, 3e-5, 1e-4, 0.15, 0.15]) {
        assert!(e < tol, "{e} vs {tol}");
    }
}
