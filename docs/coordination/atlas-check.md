# Stage shadow checks

## Capture preview bf678d4f27d2

Chrome 159.0.8154.113 on Windows, NVIDIA Lovelace, 812 × 562 Stage. The packaged preview used the patched scenes with eight warmup and 32 timed samples. The new Stagehand undo control restored the initial shadow depth after the box move. Offline reopen reproduced depth, tile assignments and colors for every count. These are browser frame intervals. Heap excludes GPU allocations.

| Lamps | Tile px | Initial median / p95 ms | Front median / p95 ms | Drag median / p95 ms | Drag area | Initial JS heap MiB |
| --- | --- | --- | --- | --- | --- | --- |
| 9 | 512 | 9.95 / 10.8 | 10 / 10.6 | 10 / 10.8 | 2.02% | 56.9 |
| 21 | 256 | 9.95 / 10.8 | 10 / 10.6 | 10 / 10.6 | 2.19% | 61.7 |
| 57 | 256 | 10.05 / 11.1 | 9.95 / 10.8 | 10 / 10.8 | 2.41% | 74.4 |

### Compact software comparison

Add `--compact` to the command below for a 1024 × 620 window with a 530 × 322 Stage, two warmup frames and eight samples. Both Lovelace and SwiftShader passed both cameras, box motion, depth readback, offline reopen and undo for all counts on `bf678d4f27d2`. These short runs check correctness. SwiftShader at 1550 × 960 timed out waiting for frames during placement at nine lights. Full-size software rendering remains unverified.

| Lamps | Lovelace drag median ms | SwiftShader initial median ms | SwiftShader front median ms | SwiftShader drag median / p95 ms |
| --- | --- | --- | --- | --- |
| 9 | 9.9 | 332 | 297 | 336.2 / 361.6 |
| 21 | 10.1 | 366.15 | 307.65 | 396.8 / 407.6 |
| 57 | 10 | 505.4 | 367.25 | 515.3 / 539.6 |

## Capture preview 7bad1bd

Chrome 159.0.8154.113 on Windows, patched fixtures, automatic quality. At a 1550 × 960 window with an 812 × 562 Stage, NVIDIA Lovelace completed 32 measured frames after eight warmup frames. Dragging a caster changed the depth texture. A separate offline browser context reproduced every depth sample, tile assignment and captured color. Undo restored the initial map. The three reopened depth digests match the earlier scissor measurements.

| Lamps | Tile px | Initial median / p95 ms | Front median / p95 ms | Drag median / p95 ms | Drag area | Initial JS heap MiB |
| --- | --- | --- | --- | --- | --- | --- |
| 9 | 512 | 10.0 / 10.5 | 9.95 / 10.8 | 9.9 / 10.6 | 2.02% | 45.0 |
| 21 | 256 | 10.1 / 11.0 | 9.95 / 10.9 | 9.8 / 11.1 | 2.19% | 50.6 |
| 57 | 256 | 10.1 / 11.0 | 9.95 / 10.9 | 9.9 / 10.8 | 2.41% | 61.3 |

Small window comparison at 1024 × 620 with a 530 × 322 Stage. Use `{suffix:'-patched',viewport:{width:1024,height:620},samples:8,warmup:2,timeout:180000}`. The harness closes Projects after import because it can cover the view cube. Both adapters passed the two camera and capture checks. Software rendering was slow. This short run overlapped other tests and establishes correctness only. JS heap measurements exclude GPU allocations.

| Lamps | Lovelace initial / front median ms | SwiftShader initial / front median ms | SwiftShader initial / front p95 ms |
| --- | --- | --- | --- |
| 9 | 10.2 / 9.85 | 366.15 / 316.4 | 495.3 / 327.7 |
| 21 | 10.25 / 10.0 | 417.95 / 343.5 | 544.0 / 368.1 |
| 57 | 10.05 / 10.05 | 551.5 / 409.75 | 749.4 / 432.8 |

## Running the checks

Run with output disabled. No devices or AI provider are needed. A WGPU adapter with compute support is required for depth readback.

```powershell
$env:STAGE_BENCH_DIR = Join-Path $env:TEMP 'schema-stage-atlas'
cargo test --locked -p atelier --lib stage_atlas_projects -- --ignored --nocapture
cargo test --locked -p atelier --lib stage_atlas_benchmark -- --ignored --nocapture
```

To verify a packaged preview, set `STUDIO_TEST_SITE` to its absolute `site` directory. With Playwright Core and Chrome available, run `node apps/studio/release/test-stage-atlas.cjs` from the repository root in the same shell. This starts a disposable loopback server, logs the package and browser versions and checks 9, 21 and 57 patched lamps with motion and offline reopen. Set `STUDIO_TEST_SWIFTSHADER=1` for a separate software run and confirm the adapter in each result.

On undo the probe waits for a fresh shadow pass before comparing depth. During a local 21-light check of `6e83675cbb14` the earlier camera-only wait returned the moved digest even after the editor showed the restored box. A missing pass or mismatched depth still fails the check.

For a browser run, use a Playwright Chromium browser with WebGPU enabled and pass a Studio base URL including the trailing slash.

```js
const check = require('./apps/studio/release/test-stage-atlas.cjs')
await check(browser, base, process.env.STAGE_BENCH_DIR)
await check(browser, base, process.env.STAGE_BENCH_DIR, { suffix: '-patched' })
await check(browser, base, process.env.STAGE_BENCH_DIR, { motion: true, suffix: '-patched' })
await check(browser, base, process.env.STAGE_BENCH_DIR, { motion: true, reopen: true, suffix: '-patched' })
```

## Test scenes

The optional `reopen` check requires motion, WebGPU compute and a secure context (HTTPS or loopback). It reads the full Depth24Plus texture through a test-only compute shader into 32-bit floats. Expect an extra two 16 MiB buffers during readback at 2048 × 2048. Each measurement waits for two fresh Stage uploads before fencing the GPU queue. Updated hit targets alone can arrive while the previous frame is still visible.

The check requires a nonempty depth map that changes with the drag. It exports the moved project, starts a separate browser context, loads Studio and switches that context offline before import. The receiver must reproduce all captured colors, tile assignments and the SHA-256 digest of every depth sample. Undo in the original window must restore the exact initial depth. Digests are compared on one adapter within the run. Different platforms may round differently. Collect performance numbers separately without readback.

The optional motion run closes Projects, selects free placement, drags a new box into Stage and moves it with real pointer events. It checks the captured light count, nonempty shadow updates, one transform transaction and undo. After eight warmup steps it expects each mesh upload to update just one 64-byte matrix, at a stable offset in the instance buffer. The reported intervals measure time between moving mesh uploads and include Chrome pointer scheduling. They do not measure input-to-display latency. The tile count includes warmup. The stationary and front views still check captured values and verify that switching cameras reuses the atlas.

Original Temple sections share a static batch until moved. When up to eight objects change pose together, the renderer can separate them into instances on the first update. Subsequent moves reuse the vertex and index buffers. The native test `dragging_an_original_section_reuses_geometry_after_the_first_move` checks this on the original kit. For larger groups, rebuilding the batch limits draw calls.

Each project has the Temple kit, its six helpers and nine physical lamps, a box caster, and 0, 12 or 48 added spots. The test arranges the lights above the Temple and sets their actual stacks to a constant #402010 to make byte comparisons meaningful. The paired files differ in the routing of added lights. Default files retain Builder's No output setting. The patched copies use separate addresses on universe 2. Neither enables transmission.

The mixer retains post-gain encoded bytes for unpatched fixtures in a transient map. Only an explicitly authored spotlight can use these bytes for Stage illumination. They do not occupy slots, count as a hardware capture, or enter serialized snapshots. A missing capture on a routed fixture still renders dark.

The native test reads every shadow depth texel through a compute shader. Camera movement must leave depth untouched. Moving one light must update one tile and match a complete redraw. Moving the box through a beam must change depth in the affected tiles. A clean reopen must reproduce the same atlas and colors. The 2048 × 2048 Depth24Plus texture is shared by the lights in each Stage. A 32-bit backing would take 16 MiB before driver overhead. The test allocates additional buffers for readback.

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

The renderer checks immutable image identity, material bindings, draw ranges and mesh buffer sizes before reuse. The original run rewrote geometry on motion. See the selective update results below for the current path. The native test also replaces an image with a distinct allocation of the same dimensions to check resource invalidation.

## Classic viewport comparison

Use the default unrouted test scenes above. Pass a local copy of the archived Temple web root from production 30095a4983ef, with the classic HTML saved as index.html. Supply builder, geometry, gizmo, scene-three and kit modules, temple.glb and temple-panel-0 through -2 PNGs. The test intercepts requests in the classic page and serves only these files. Each renderer runs in a separate disposable browser context.

```js
const compare = require('./apps/studio/release/compare-stage.cjs')
await compare(browser, base, classicRoot, process.env.STAGE_BENCH_DIR, outputDirectory,
  [9, 21, 57], ['overview', 'corner'])
```

The runner saves cropped PNGs and comparison.json. Studio uses Full resolution and Clean view. The classic renderer receives the camera and lights reconstructed from the actual projection uniforms. Checks cover directions, camera position, stack RGB, texture availability, count and render scale. The same box and Temple are present in both views. Ambient is 0.25 with different sky and material models. The comparison uses a common field of view and an 812 × 562 viewport.

The table uses 64 timestamp intervals after 16 warmups. Studio runs the entire 1550 × 960 editor with motion diagnostics and records camera buffer updates. Classic runs its viewport alone. Both intervals include browser scheduling. They measure cadence and cannot establish equivalent GPU cost. The highlight column gives the percentage of pixels with any channel at least 250, including saturated colours. Treat it as a warning about lost detail, alongside visual inspection.

### Two perspectives on 7bad1bd6c1ec

Without the optional angle list the runner keeps the original overview filenames and behaviour. The second view uses Studio’s Isometric preset followed by Perspective. The test checks equal positive offsets from the target along all three axes. A horizontal rear view was discarded because Classic limits the camera to slightly above horizontal and failed the eye position check.

Chrome 159.0.8154.113 on Windows with NVIDIA Lovelace, packaged preview on loopback and archived Classic 30095a4983ef. All six pairs matched at 857 scene triangles. Each pair of figures lists Studio first, then Classic.

| Lamps | Camera | Median ms | p95 ms | Mean luma | Highlights % |
| ---: | --- | --- | --- | --- | --- |
| 9 | Overview | 10 / 10 | 10.5 / 10.1 | 27 / 28.6 | 0 / 0.12 |
| 9 | Corner | 10 / 10 | 10.7 / 10.2 | 20.3 / 26.1 | 0 / 0.10 |
| 21 | Overview | 9.9 / 10 | 10.5 / 10.2 | 33.1 / 31.9 | 0 / 0.78 |
| 21 | Corner | 9.9 / 10 | 10.7 / 10.2 | 24.3 / 28.7 | 0 / 0.61 |
| 57 | Overview | 9.9 / 10 | 10.7 / 10.1 | 70.3 / 65 | 0 / 5.45 |
| 57 | Corner | 10.1 / 10 | 10.7 / 10.1 | 47.6 / 44.9 | 0 / 2.09 |

Both 57-light views show a brighter foreground floor and softer lattice shadows in Studio. Classic has much brighter roof highlights. A single gain adjustment would push the floor and roof in the same direction. Compare their shading separately in future changes.

### Earlier overview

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

## Selective caster updates on 7f0a1f5

Transform-only updates test both the old and new placement bounds against each light's clip planes. Dark lights retain cached projections and receive the same invalidation checks. A caster crossing a light volume between two sampled positions only matters if it intersects the volume at either endpoint. Untracked geometry changes keep the full redraw path. Repeated modules and imported GLBs use placement transforms. Small sets of up to eight unique singleton shapes per material batch also use this path. Unique source sections and larger singleton sets stay batched.

Windows Vulkan on the RTX 4070 Laptop, driver 617.42, passed pipeline validation and the 2048² depth readback benchmark. Moving the second box from x = −8 m to −40 m removed it from the outer beams. Moving to −41 m affected no beams. Returning to −8 m updated the same tiles as removal. All sampled depth texels matched new renderers, and the return to −3 m matched the original map. Moving through the center still updates all overlapping lights. Each camera used the 640 × 360 native Stage with yaw 0.58 / 1.78 respectively.

| Lights | Updated on exit / outside / return | Mixer ms | Cached wall ms | Queue interval ms |
| --- | --- | --- | --- | --- |
| 9 | 4 / 0 / 4 | 1.693 | 1.01 / 1.11 | 1.00 / 1.09 |
| 21 | 6 / 0 / 6 | 2.433 | 2.47 / 2.48 | 2.39 / 2.41 |
| 57 | 17 / 0 / 17 | 3.864 | 5.35 / 5.08 | 5.27 / 5.00 |

Chrome 159.0.8154.113, NVIDIA Lovelace, 812 × 562 Stage on the public alias. The probe verified all colors, distinct tile slots, and zero camera-induced shadow passes. Values are initial / front medians in ms over 32 submission intervals after eight warmups. These cached frames do not measure drag speed. Heap figures are point samples affected by garbage collection.

| Lights | f11a252 median | 7f0a1f5 median | 7f0a1f5 p95 | JS heap MiB |
| --- | --- | --- | --- | --- |
| 9 | 11.70 / 11.75 | 11.70 / 11.70 | 12.70 / 12.60 | 45.5 / 28.3 |
| 21 | 11.40 / 11.65 | 11.65 / 11.60 | 12.60 / 12.80 | 52.1 / 37.4 |
| 57 | 11.60 / 11.50 | 11.65 / 11.65 | 12.70 / 12.80 | 65.8 / 63.4 |

Windows software WebGPU remains unreliable. Forced SwiftShader timed out at 1550 × 960 and then lost its device with a shorter sample. At 1024 × 620 the camera change failed. At 1280 × 720 Chrome reported a lost device after seven observed intervals with nine lights. No software cadence results are inferred from these failures. The probe accepts optional viewport, samples, warmup and timeout arguments. Linux CI runs the native depth comparison under Mesa Vulkan separately.

## Mesa depth comparison and public preview recheck

[Linux run 52664248647](https://github.com/domjancik/schema-rs/actions/runs/52664248647) at `65ad18b` used Mesa 25.2.8 llvmpipe, LLVM 20.1.2, Vulkan on CPU. The pipeline test and full atlas readback passed. For all counts, changing cameras preserved the shadow atlas. The moving caster changed precisely the tiles redrawn, including zero while outside. Returned depth matched the initial scene. The standalone engine compared the browser's complete and lighting-only downloads at 40 Hz for 120 frames. All 15 poses and universe bytes matched across 80 output changes.

| Lights | Exit / outside / return | Mixer ms | Wall ms at yaw 0.58 / 1.78 |
| --- | --- | --- | --- |
| 9 | 4 / 0 / 4 | 1.007 | 34.64 / 38.07 |
| 21 | 6 / 0 / 6 | 1.380 | 63.65 / 68.21 |
| 57 | 17 / 0 / 17 | 2.446 | 162.89 / 157.22 |

Chrome 159.0.8154.113 on NVIDIA Lovelace, public alias at `e1bb870`. Stage measured 812 × 562. Eight warmups and 32 samples per view. No renderer or capture source changes since the Mesa run. The figures below are cached submission intervals for the initial / front views. They do not predict interactive drag speed or GPU memory consumption.

| Lights | Tile px | Median ms | p95 ms | JS heap MiB |
| --- | --- | --- | --- | --- |
| 9 | 512 | 11.70 / 11.60 | 12.70 / 12.70 | 43.5 / 34.2 |
| 21 | 256 | 11.60 / 11.75 | 13.30 / 13.10 | 51.3 / 38.7 |
| 57 | 256 | 11.50 / 11.85 | 15.10 / 12.90 | 7.8 / 6.2 |

## Browser depth recovery, 30 December 2026

The [public build](https://schema-temple-builder-afjhl2tzt-domjanciks-projects.vercel.app) at `1ad3427` and its local package both passed the offline comparison in Chrome 159.0.8154.113 on NVIDIA Lovelace, Stage 812 × 562. The local package repeated 21 and 57 twice. All three projects used the patched capture-only variant. Moving the new box changed depth. The fresh offline import reproduced the moved map, RGB values and tile slots exactly. Undo restored the original map. The digest prefixes below identify the moved maps.

Performance came from a separate public run without depth readback. Each column of intervals gives median / p95 milliseconds for 32 samples following eight warmups. Every moving mesh upload was 64 bytes. The camera change reused the atlas at each count.

| Lights | Tile px | Initial ms | Front ms | Drag ms | Initial / front JS heap MiB | Moved depth |
| --- | --- | --- | --- | --- | --- | --- |
| 9 | 512 | 11.80 / 12.90 | 11.65 / 12.20 | 11.50 / 12.90 | 44.6 / 52.9 | `b5081614eb53` |
| 21 | 256 | 11.70 / 13.00 | 11.75 / 12.60 | 11.70 / 12.30 | 48.9 / 66.1 | `6c0d9bebd3e7` |
| 57 | 256 | 11.70 / 14.20 | 11.65 / 12.60 | 11.70 / 24.80 | 10.6 / 59.1 | `3633188a002e` |

This path intersects all beams. The 57-light run recorded 2,280 tile updates over 40 drag steps. The slower p95 warrants investigation on additional adapters. The native isolated-tile test covers sparse changes.

## Moving shadow regions, 30 December 2026

[Preview c388d72](https://schema-temple-builder-o1ckews9x-domjanciks-projects.vercel.app) · [previous build](https://schema-temple-builder-afjhl2tzt-domjanciks-projects.vercel.app). Production stayed at `30095a4`.

The same device, viewport, sample counts and patched scenes passed the offline check with the exact three digests above. During a drag the probe checks that every scissor stays inside its tile and that moving a box causes no projection buffer writes. The percentage is the sum of scissor areas divided by the sum of the touched tile areas. Draw calls and vertex processing still occur for each intersecting light.

| Lights | Area redrawn | Light matrix uploads | Public drag median / p95 ms | Packaged drag median / p95 ms |
| --- | --- | --- | --- | --- |
| 9 | 2.02% | 0 | 11.7 / 12.8 | 11.4 / 12.4 |
| 21 | 2.19% | 0 | 11.5 / 12.4 | 11.6 / 12.4 |
| 57 | 2.41% | 0 | 11.7 / 13.0 | 11.7 / 16.8 |

The depth reads happen before and after the timed moves. Browser event scheduling varies between runs. Native Vulkan on RTX 4070 Laptop, driver 617.42, also matched fresh renders through repeated casts, exit and reentry at each count. Sparse exit redrew 4, 6 and 17 tiles respectively. Moving farther outside redrew none.
