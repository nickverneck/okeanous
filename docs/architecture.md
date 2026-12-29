# Architecture

The dependency direction is Ocean Lab → okeanous-bevy → okeanous. The workspace holds four packages. All three libraries can be consumed separately. The app also depends directly on the physical models and on the browser adapter for WASM.

- **okeanous** stores SI data, analytical modes including [second-order Stokes waves](wave-models.md#second-order-stokes-waves), the forward and inverse maps, pressure traction and an object-safe `OceanField: Send + Sync`. The default CPU backend uses f64 glam vectors. No global clocks, adapters, file access or random initialization are required for queries.
- **spectrum** adds rustfft behind a feature. A reusable plan produces surface or volumetric snapshots. A rolling stream retains the last endpoint, FFT scratch and depth factors. See the [field selection guide](engine.md). A caller can parallelize independent times or regions. FFT evaluation is separate from spatial lookup.
- **interaction** provides harmonic tides, a stretched Airy column and pressure and volume quadrature. **coastal** enables a depth-averaged solver with moving wet boundaries and a separate regular-wave transect. With both `coastal` and `spectrum`, [incoming long waves](surf.md) can force the grid. The optional breaking model operates on local depth and discharge.
- **okeanous-gpu** takes a spectral plan and caller-owned wgpu device. Compute is isolated from the Bevy adapter and the WebGL2 browser path.
- **openfoam** adds native standard-library file and process APIs only when requested. Browser builds exclude the module.
- **okeanous-bevy** packs analytical state into shader uniforms or samples a supplied CPU snapshot onto a grid. The plugin does not advance physical time. The application chooses clock and update order.
- **ocean-lab** owns input, render quality, presets, timing, platforms and one-way followers. Ocean XR is the WASM build of this scene with a dedicated JS host. The XR SDK owns session and viewpoint management.

## Extending

Implement `environment`, `capabilities` and `surface` for new fields. The default point query assumes a uniform bed and uses configured steady current and hydrostatics when advertised. Override `sample` for any other velocity, bed or pressure law. Batch queries reuse a caller buffer and stop at the first error, leaving the successful prefix. A snapshot must reject unsupported time values. Keep time and frame together, including across worker boundaries. Use `parametric_surface` for grid tessellation and `surface` for world queries. Only supply spatially complete snapshots to the current renderer.

glam 0.33.12 matches Bevy math. RustFFT 6.4.1 supports complex transforms and a portable scalar path, verified by WASM compilation. A complex traveling-wave representation avoids a separate real FFT dependency. Dense linear algebra, collision engines, ML and compute frameworks are deferred until a measured workload needs them. The actual browser path uses WebGL2 vertex and fragment shaders without compute.
