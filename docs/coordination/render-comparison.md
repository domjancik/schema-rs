# Compare Studio with the original Temple renderer

From apps/studio, with playwright-core and Chrome installed, run

    node release/test-temple-reference.cjs <classic-root> <packaged-temple-site> <empty-output-directory>

Supply a trusted local Classic checkout with public assets and studio/web bindings. The test checks that the source project has output disabled. Browser requests stay local. Classic files are served by interception. The test needs neither the old backend nor a hosted project.

The output contains comparison.json with source fingerprints, camera poses, colors, adapter and timings, plus paired overview and orbit PNGs. Keep these outside the repository. Compare the silhouette and perforations, pool of light at the door and shadow across the grid. The test checks both camera projections in screen space and verifies a change in viewing direction. Each of nine lights is matched by position, checked for direction and half-angle, then checked against the paused Studio RGB after Classic applies its intensity. Depth conventions, materials, environment and overlays differ. The test does not assert pixel equality.

## Windows preview 22c6e11d3f5c.1083c1e0269b

Chrome 159.0.8154.113 on NVIDIA Lovelace, 812 × 562 viewport, Studio scale 1, Classic kit SHA-256 prefix 33cb2f27e82a. Both poses passed. The wood and background were darker at Studio Ambient Low. Floor shadows had higher contrast. Studio also drew beam guides and numbered helpers. Door cutouts and the stepped silhouette aligned in both views.

| Live renderer | Median interval | 95th percentile |
| --- | ---: | ---: |
| Studio WebGPU | 11.5 ms | 12.5 ms |
| Classic Three.js | 11.6 ms | 12.2 ms |

Each sample covers 120 successive render intervals after warmup, before pausing to match the lights. The probes observe WebGPU submissions and Three.js render calls. They do not measure completed GPU time or guarantee throughput on other systems.

Separately, test-firefox-stage.cjs on Playwright Firefox 144.0.2 measured 49.74 Studio updates/s with 15 fixtures and 57.77 with 16, at scale 1 and maximum queue depth two. The earlier 3d8a57e sample used scale 0.75, so the two runs cannot isolate a speed change. These ten-second samples do not characterize sustained load.
