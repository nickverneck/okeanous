# Ocean XR field test

Build with `./dev package`. This produces a self-contained headset.zip with a static dist tree and serve.py. The headset runs the WASM locally. No emulator code, keys or tracking reports belong in the archive.

From the repository run `./dev lan` on a trusted network. This binds the outbound IPv4 interface and serves only dist. On this workstation open https://192.168.50.56:8444/ on the headset. For another address set HOST explicitly. The default creates a short-lived local root, signs the IP certificate, deletes the signing key and prints the fingerprint. Transfer only `.tls/192.168.50.56/root.crt` through a trusted channel, verify the fingerprint on the device and trust it for this test only where the headset supports it. Remove trust afterwards. No device trust settings are changed automatically. If the browser cannot use a custom CA, supply a trusted certificate for a LAN-resolvable hostname. Do not bypass certificate warnings. From an extracted archive, use the following command with your own credentials and browse to the matching DNS name on port 8444.

```sh
HOST=0.0.0.0 PORT=8444 CERT=/path/to/fullchain.pem KEY=/path/to/key.pem python3 serve.py
```

On development loopback, run `npm ci --prefix web`, `./dev web`, `./dev serve`. Visit http://127.0.0.1:8042/ for desktop and http://127.0.0.1:8042/?iwer for embedded Quest 3 emulation. Use HEADED=1 for graphics hardware with Chromium. Run `./dev smoke`, `./dev xr` and `./dev benchmark` in another terminal. The emulator runs only on loopback.

## Hardware protocol

1. Record device, OS, browser, refresh setting, commit, battery and build options. Use an unobstructed stationary play area. Stop on discomfort.
2. Start at default scale, select Enter VR. Check the platform below, all directions at the horizon, vertical alignment and relative depth of markers. Translate and turn the head, check each eye separately and change presets with a trigger.
3. Exit and save the report. Expect two lastViews, an external framebuffer on hardware, local-floor when available, and no errors. Repeat after interruption and re-entry. Reports may contain poses. Review before sharing.
4. Compare 20-minute runs on each device at full resolution and `?scale=0.75&cells=80&waves=4`. Save reports after each run. Inspect frame interval tails, tracking loss, thermal throttling and visible judder. At 72 Hz the *whole app* has 13.89 ms. Verify capacity with additional representative workload. Emulated and physical results must remain separate.

The pinned bevy_wxr application owns tracking, viewports, projections, WebGL2 context and synchronous presentation via the SDK host. The plugin updates one grid and material per application update. GPU vertex evaluation runs for each view. WebGPU availability does not select a WebXR backend. Native OpenXR has not been exercised here.
