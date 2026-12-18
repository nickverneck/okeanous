# Scope and ownership

Okeanous owns ocean state, solvers, environmental queries, ocean meshes, water shading and ocean-specific CFD exchange. Bevy is an adapter. The external XR SDK handles tracking and presentation. Consumers own rigid bodies, controllers, cameras outside XR, and domain-specific behavior.

The future Naval SDK supplies geometry, mass properties, stability, propulsion, hull preparation and response. It may sample a field, integrate pressure patches and send disturbances when a solver supports them. Okeanous neither advances a hull nor defines what an interacting object represents. The orange markers are application fixtures.

A general acceleration library for CFD, if warranted after profiling, belongs outside this workspace. There is no linked OpenFOAM solver, generic CAD kernel, learned turbulence closure or game logic here.
