# Physical conventions

Use local Cartesian coordinates in metres, right handed with +X east, +Y up and +Z south. X × Y = Z. Horizontal vectors are (X,Z). A field position is absolute in this local frame. The grid assumes a flat Earth. Map geodetic coordinates to a local tangent plane in the consumer. No datum, curvature or geographic correction is inferred.

Directions point toward motion. Angles in the Rust API are radians from +X toward +Z. For meteorological wind *from* bearing B clockwise from north, in radians, use U(−sin B, cos B). Wind is measured at 10 m for the wind-sea model. Application angle controls use degrees. Time is f64 seconds from a simulation epoch, independent of UTC and display refresh. Preserve the epoch, time steps, model parameters and seed for replay.

| Quantity | Default | Interpretation |
|---|---:|---|
| g | 9.81 m/s² | Positive downward magnitude |
| Density | 1025 kg/m³ | Uniform prescribed value |
| Pressure at surface | 101325 Pa | Atmospheric reference |
| Current | (0,0) m/s | Uniform horizontal drift |
| Mean level | 0 m | Lab uses −1 m below platform |
| Depth | 100 m | Lab uses 80 m. Bed is level minus depth |
| Temperature and salinity | absent | Optional °C and g/kg metadata, no equation of state |

For quasi-static tides, `interaction::tide` sums harmonic amplitudes times cos(2πt/T + phase) for level and horizontal current. The bed stays fixed as depth changes. Time-dependent current advection requires integrating displacement separately.

`interaction::Airy` uses the analytical zero-chop surface with linear finite-depth column kinematics. With depth h, surface elevation η above the mean and y measured from mean level, stretch z = h(y−η)/(h+η). Each component contributes horizontal velocity aω sin θ cosh k(z+h)/sinh kh in its travel direction and vertical velocity −aω cos θ sinh k(z+h)/sinh kh. Add the current to horizontal velocity. Gauge pressure is ρg[−y + Σ a sin θ cosh k(z+h)/cosh kh]. This enforces zero surface pressure and bed-normal velocity. Ratios use scaled exponentials. Restrict to small steepness and amplitude relative to depth. Stretching is an approximation beyond first order. See [linear wave theory](https://www.oas.org/cdcm_train/courses/course21/chap_05.pdf).

The wet interval includes both surface and bed. Flat water uses gauge pressure ρg(level − y) in Pa and fluid velocity equal to the current. Add atmospheric pressure only when absolute pressure is required. Gerstner and surface-only FFT snapshots leave pressure and subsurface velocity absent. Airy, [spectral columns](engine.md) and shallow-water fields implement wet-column laws. Surface label derivatives are kinematics of the chosen model.

Use explicit Band inputs or derive a band from wind. Lab presets scale a fixed eight-mode series for repeatable comparisons. They have no Beaufort or Douglas rating. Beaufort classifies wind and Douglas describes sea conditions. Neither uniquely determines a directional spectrum. The optional spectrum module also imports measured frequency bands. Forecast ingestion and fetch-limited growth remain open.
