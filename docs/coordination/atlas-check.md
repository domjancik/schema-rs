# Stage shadow checks

Run with output disabled. No devices or AI provider are needed. A WGPU adapter with compute support is required for depth readback.

```powershell
$env:STAGE_BENCH_DIR = Join-Path $env:TEMP 'schema-stage-atlas'
cargo test --locked -p atelier --lib stage_atlas_projects -- --ignored --nocapture
cargo test --locked -p atelier --lib stage_atlas_benchmark -- --ignored --nocapture
```

For a browser run, use a Playwright Chromium browser with WebGPU enabled and pass a Studio base URL including the trailing slash.

```js
const check = require('./apps/studio/release/test-stage-atlas.cjs')
await check(browser, base, process.env.STAGE_BENCH_DIR)
await check(browser, base, process.env.STAGE_BENCH_DIR, { suffix: '-patched' })
```

## Test scenes

Each project has the Temple kit, its six helpers and nine physical lamps, a box caster, and 0, 12 or 48 added spots. The test arranges the lights above the Temple and sets their actual stacks to a constant #402010 to make byte comparisons meaningful. The paired files differ in the routing of added lights. Default files retain Builder's No output setting. The patched copies use separate addresses on universe 2. Neither enables transmission.

The mixer retains post-gain encoded bytes for unpatched fixtures in a transient map. Only an explicitly authored spotlight can use these bytes for Stage illumination. They do not occupy slots, count as a hardware capture, or enter serialized snapshots. A missing capture on a routed fixture still renders dark.

The native test reads every shadow depth texel through a compute shader. Camera movement must leave depth untouched. Moving one light must update one tile and match a complete redraw. Moving the box must invalidate geometry and change depth. A clean reopen must reproduce the same atlas and colors. The 2048 × 2048 Depth24Plus texture is shared by the lights in each Stage. A 32-bit backing would take 16 MiB before driver overhead. The test allocates additional buffers for readback.

The browser probe observes the real uniform writes and shadow passes. Its 32-sample intervals after eight warmups measure submission cadence. They do not measure presentation or isolated GPU execution. JavaScript heap readings exclude device allocations.

## Native run on Windows

RTX 4070 Laptop, Vulkan driver 617.42, 640 × 360 offscreen Stage, unoptimized test build. Mean milliseconds over 16 cached frames after three warmups, shown in yaw order 0.58 / 1.78. Mixer timings cover 32 separate evaluations. GPU queue timestamps include idle time between submissions. The columns overlap and should not be added together.

| Lights | Tile | Mixer | CPU submit | GPU queue interval | Wall |
| --- | --- | --- | --- | --- | --- |
| 9 | 512 | 1.79 | 1.11 / 1.17 | 1.24 / 1.25 | 1.27 / 1.33 |
| 21 | 256 | 2.52 | 1.63 / 1.39 | 1.76 / 1.48 | 1.81 / 1.52 |
| 57 | 256 | 4.37 | 2.62 / 2.73 | 2.78 / 2.98 | 2.81 / 3.02 |

All three scenes passed exact depth, tile isolation, capture and reopen comparisons. A fresh renderer supplies the reference redraw. Changing the model generation by hand would instead mark the composed scene as a newly loaded external asset.

## Browser run on preview 0.4.1-preview+663b3ebf480f.db97cd31d90b

Windows, Chrome 159.0.8154.113 headless, NVIDIA Lovelace, 1550 × 960 window and 812 × 562 Stage. Both routing variants matched the expected light counts and RGB for every lamp. Switching to front view retained the tile assignments without any new shadow pass.

| Lights | Added spots | Initial median / p95 ms | Front median / p95 ms | JS heap MiB initial / front |
| --- | --- | --- | --- | --- |
| 9 | None | 9.85 / 10.9 | 10.05 / 11.5 | 48.5 / 34 |
| 21 | Unpatched | 10.05 / 11.4 | 10.05 / 12.5 | 53 / 38.3 |
| 57 | Unpatched | 10.15 / 10.7 | 10 / 11.8 | 65.4 / 49 |
| 21 | Patched | 10 / 13.1 | 10 / 10.4 | 8.9 / 55 |
| 57 | Patched | 9.9 / 11.2 | 9.95 / 10.8 | 11.9 / 71.2 |

This is a desktop correctness baseline. Still measure lower-power hardware, resident GPU memory, end-to-end capture latency and sustained animated shadows separately. Heap samples vary with garbage collection.

## Animated caster check

The [parent test](../../apps/studio/release/test-stage-parent.cjs) drives an unpatched spotlight with a looping Bézier path and places a box beneath it in the hierarchy. It samples the mesh generation, projected pick bounds and edit count 24 times at 100 ms intervals. On `663b3eb` the mesh and pick bounds never moved. On `1fbf882` and `46f45e9` both moved without adding edits.

In Chrome on the same desktop, an extra probe summed byte lengths passed to WebGPU writeTexture across the whole app between Stage uniform writes after three warmups. On `1fbf882` the run included 1,762 MiB over 136 submissions with a mean interval of 18.15 ms. On `46f45e9` it included 5.70 MiB over 211 submissions at 11.69 ms. These are single short runs, not GPU memory usage or display frame rates. The committed test checks the stable invariant that the initial Stage material uploads are observed and none repeat during motion.

The renderer checks immutable image identity, material bindings, draw ranges and mesh buffer sizes before reuse. It rewrites geometry and invalidates the shadow cache when a caster moves. The native test also replaces an image with a distinct allocation of the same dimensions to check resource invalidation.

## Classic viewport comparison

Use the default unrouted test scenes above. Pass a local copy of the archived Temple web root from production 30095a4983ef, with the classic HTML saved as index.html. Supply builder, geometry, gizmo, scene-three and kit modules, temple.glb and temple-panel-0 through -2 PNGs. The test intercepts requests in the classic page and serves only these files. Each renderer runs in a separate disposable browser context.

```js
const compare = require('./apps/studio/release/compare-stage.cjs')
await compare(browser, base, classicRoot, process.env.STAGE_BENCH_DIR, outputDirectory)
```

The runner saves cropped PNGs and comparison.json. Studio uses Full resolution and Clean view. The classic renderer receives the camera and lights reconstructed from the actual projection uniforms. Checks cover directions, camera position, stack RGB, texture availability, count and render scale. The same box and Temple are present in both views. Ambient is 0.25 with different sky and material models. The comparison uses a common field of view and an 812 × 562 viewport.

The table uses 64 timestamp intervals after 16 warmups. Studio runs the entire 1550 × 960 editor with motion diagnostics and records camera buffer updates. Classic runs its viewport alone. Both intervals include browser scheduling. They measure cadence and cannot establish equivalent GPU cost. The highlight column gives the percentage of pixels with any channel at least 250, including saturated colours. Treat it as a warning about lost detail, alongside visual inspection.

Windows Chrome on NVIDIA Lovelace. The prior preview was 4a74251538b5. The new one was 3f64ff71d910, served from the exact packaged site on loopback. Studio and Classic both drew 857 scene triangles after restoring the three timber frames.

| Spots | Median / p95 ms Studio | Median / p95 ms Classic | Mean luma prior / Studio / Classic | Highlights % prior / Studio / Classic |
| --- | --- | --- | --- | --- |
| 9 | 11.6 / 12.3 | 11.55 / 12.3 | 28.2 / 27 / 28.6 | 0.01 / 0 / 0.12 |
| 21 | 11.6 / 12.6 | 11.5 / 12.3 | 38.9 / 33.1 / 31.9 | 1.17 / 0 / 0.78 |
| 57 | 11.6 / 12.6 | 11.7 / 12.3 | 114.3 / 70.3 / 65 | 37.22 / 0 / 5.45 |

The old 57-light capture had bright overlapping cone boundaries above the building. Shift+H and disabling guides now remove those shells. Surface illumination, the patterned shadows and door surrounds remain. The new lattice is smoother at distance with filtered mip levels, while the atlas keeps the original cutout mask. The floor remains lighter near the camera than Classic at 57 lights. This measurement does not cover low-power devices, sustained loading or frames with guides enabled.

## Shared meshes and moving objects

Revision c402d84a4736 uses GPU instances for compatible repeated modules. Different finishes and mirrored winding have their own batches. Procedural UV coordinates depend on dimensions, so differently stretched boxes can require separate meshes. Opaque GLB components share geometry by resource. Blended components keep their drawing order. The preview budget still counts the expanded geometry. Each Stage view currently maintains its own device cache.

The native `stage_atlas_benchmark` also moves one of two box casters and compares all depth texels with a new renderer drawing both boxes as independent world-space geometry. The comparison passed with 9, 21 and 57 lamps on Windows Vulkan, NVIDIA RTX 4070 Laptop. Camera-only changes and single-light tile isolation checks passed too.

For a repeatable browser transfer measurement, use two new Playwright pages at 1550 × 1150 in Chrome, device scale 1, service workers blocked. Supply each Studio site URL with its trailing slash.

```js
const measure = require('./apps/studio/release/measure-instances.cjs')
await measure(previousPage, previousBase, false)
await measure(currentPage, currentBase)
```

The test places 16 identical domes, then drags one across the plan with 24 mouse steps. It counts actual WebGPU writes to Stage geometry buffers, excluding Vello UI, material and light uniforms, depth and texture traffic. Both versions display 16,384 triangles.

| Windows Chrome | Stored triangles | Initial bytes | Bytes per movement update |
| --- | ---: | ---: | ---: |
| 3c2b8cd7e681 | 16,384 | 2,555,904 | 2,555,904 |
| c402d84a4736 | 1,024 | 160,832 | 1,088 |

The new movement stream contains 16 transforms plus an identity matrix for static geometry. Each matrix uses 64 bytes. This measures upload volume only. Changes to grouping, material, source or geometry can still require full uploads.
