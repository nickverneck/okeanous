# External CFD strategy

## Current native integration

Run `./dev foam > blockMeshDict` from an initialized OpenFOAM shell. Discovery looks for WM_PROJECT_VERSION, blockMesh, interFoam and foamRun on PATH. This machine exposed none on 2026-12-18. No OpenFOAM solver, mesher, accelerator or convergence study was run.

`okeanous/openfoam` provides discovery, a rectangular tank dictionary, a single-program launcher and scalar ASCII probe parsing. The [reference dictionary](../validation/blockMeshDict) describes a 40 m section with 4 m of water and 2 m of air, 400 × 1 × 60 cells and empty transverse sides. It is a mesh input only. Map (X,Y,Z) to (X,−Z,Y) in the tank. The [blockMesh reference](https://doc.openfoam.com/2606/tools/pre-processing/mesh/generation/blockMesh/) defines the patch and block format. Mesh quality, boundary orientation and solver behavior still require real execution.

Use `launch` on a trusted, complete user-supplied case. The child runs in the case directory with stdout and stderr captured to a new file. Poll with try_wait, or kill and then wait. This controls one foreground process, with no MPI job supervision. Do not run untrusted case dictionaries. Parse only scalar columns, column 0 being time. Preserve dimensions, reference density, gravity and datum alongside any pressure series. A reduced p_rgh field requires a case-specific pressure reconstruction.

## Recommended validation path

Start with the [OpenCFD lineage v2606](https://www.openfoam.com/news/main-news/openfoam-v2606), pinned to an archived package for a reproducible pilot. The [release history](https://www.openfoam.com/download/release-history) also lists v2612. The published [wave model guide](https://doc.openfoam.com/2312/tools/processing/models/wave/) describes waveAlpha, waveVelocity, regular and solitary theories and shallow-water absorption in an earlier release. Verify names against the actual v2606 installation and matching tutorial before generating a complete interFoam case. This choice reflects documented wave tools and a stable pilot target. No distribution has won a local accuracy or performance comparison.

Separately test [Foundation 14](https://openfoam.org/release/14/) with foamRun and the incompressibleVoF module. The earlier [module reference](https://cpp.openfoam.org/v12/classFoam_1_1solvers_1_1incompressibleVoF.html) describes two immiscible isothermal phases, optional mesh motion and adaptation. Keep each distribution's dictionaries and runner separate.

1. Freeze the solver, tutorial provenance, mesh, gravity, phase properties, initial alpha.water, pressure reference, top boundary and time controls. Run blockMesh and checkMesh first.
2. Use a small regular wave, matched depth and Stokes I inlet. Establish still-water drift, three elevation gauges, reflection coefficient and volume balance. Refine mesh and timestep independently. Check interface and flow Courant numbers. Measure phase, height, velocity and reconstructed pressure against linear theory.
3. Verify absorption outside its shallow-water regime before relying on it. Add breaking waves, turbulence sensitivity, coastal bathymetry, dynamic meshes and generic moving boundaries only after baseline convergence. Validate against laboratory data before engineering use.
4. Store fields, time, dimensions, locations, mesh hash, solver version, residual histories and uncertainty alongside reduced-model datasets. Naval applications bring their own hull geometry.
5. Profile pressure solves, assembly, mesh updates, transfers and I/O. Compare the stock solver with PETSc4FOAM, NVIDIA AmgX, Ginkgo adapters and current GPU branches using equal residuals, conservation error and wall-clock accounting. See the [GPU project survey](https://wiki.openfoam.com/images/4/45/GpuFOAM.pdf). No acceleration layer is justified by current measurements.

## Licensing

Keep GPL programs external, exchange files, and retain upstream notices. No OpenFOAM program or case source is bundled. Distribution of GPL binaries or modifications requires checking the applicable license and corresponding-source obligations. Reassess combined distribution or linking before shipping. See [GPLv3 sections 5–6](https://www.gnu.org/licenses/gpl-3.0.html). The Rust wrapper is not a reimplementation of the solver.
