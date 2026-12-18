# Water renderer

![Native Gerstner markers](../benchmarks/desktop/gerstner.png)

A single square grid covers 800 m across, fading toward the atmospheric horizon between 45 and 275 m. Per-axis vertex positions are 10u + 40u³ + 350u¹¹ m for u in [−1,1]. Density increases toward the observer without stitching separate rings. The shared origin follows the centroid of active Camera3d transforms, snapped to 2 m increments. This assumes one viewer and nearby eye cameras. The scene uses a 700 m inward-facing sky sphere. Use a far plane that contains it.

The Bevy WESL module contains WGSL vertex and fragment functions. The analytical path uploads a fixed uniform block of 400 bytes with at most 12 waves. Relative phases include current advection and the common grid origin, computed in f64 before wrapping and conversion to f32. Displacement and tangent evaluation occur in the vertex shader. A CPU Snapshot instead supplies sampled heights and normals. This path rewrites a mesh when the snapshot or origin changes. Its transfers and CPU cost must be profiled before deploying it in XR.

The shader approximates water reflection with Schlick Fresnel at normal reflectance 0.0204, a procedural sky, sun glints, height-based scattering tint and a compression threshold for whitecaps. The compression indicator uses 1 minus the horizontal Jacobian determinant. Short shading ripples vary with world position and clock. Analytical grids with 80 or fewer cells disable them. Ripples, horizon blending, foam and color are cosmetic. The normal diagnostic bypasses the detail layer. No screen-space reflection, refraction buffer, GPU readback or per-eye random state is used by the application renderer.

## Approximation errors

Triangles interpolate between sampled vertices. Coarse distant geometry can alias short waves, and snapping the origin retessellates them. The mesh is most accurate near the observer. The 2 m grid snap does not solve precision loss if Bevy transforms themselves are very large. Rebase large scenes. This version renders the upper surface only and assumes the viewer is above it. No bathymetric light transport, underwater view, spray or shoreline interaction is claimed.
