# Next milestones

1. **Physical XR gate.** Use the [headset procedure](xr-integration.md) on Steam Frame first, then Quest 3. Record resolution, refresh, CPU, GPU, frame tails, interruptions, comfort and thermal drift. Repeat with and without water and with representative extra work. Choose defaults from the results.
2. **Registration and frame cost.** Measure triangle-to-field error around interacting objects. Test origin snaps and asymmetric projections. Profile shading, CPU mesh updates and GPU uploads. Evaluate a shared spectral texture, filtered slopes and GPU FFT only if supported and justified.
3. **Ocean Lab and reference data.** Add synchronized comparison, spectra plots and configuration provenance. Verify spectral convergence and directional moments over independent seeds. Compare against observed buoy spectra and laboratory gauges. Validate the external tank workflow.
4. **Coastal physics.** Add conservative shallow-water benchmarks before refraction, shoaling, breaking and run-up. Evaluate local two-way momentum exchange with simple displacement sources and compare against VOF. Preserve vessel-specific geometry and response in the consuming SDK.
5. **Research.** Consider surrogate models only after establishing validated training data, held-out regimes and error bounds. Keep neural runtimes optional.
