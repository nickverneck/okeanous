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

The wet interval includes both surface and bed. Flat water uses gauge pressure ρg(level − y) in Pa and fluid velocity equal to the current. Add atmospheric pressure only when absolute pressure is required. Moving surfaces report no pressure or subsurface velocity in this release. Surface label derivatives are kinematics of the chosen model.

Use explicit Band inputs or derive a band from wind. Lab presets scale a fixed eight-mode series for repeatable comparisons. They have no Beaufort or Douglas rating. Beaufort classifies wind and Douglas describes sea conditions. Neither uniquely determines a directional spectrum. Fetch, observations, forecasts, tides and gradual condition transitions are future inputs.
