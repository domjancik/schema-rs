# Stage GPU interface

## Studio handoff for Temple Builder

Studio's mobile Stage now uses the same Temple pieces and commands as the full Builder. The extension registration can contribute an inline kit or request a second panel alongside Stage. The visible Stage rectangle in `phone_stage.rs` is shared by scene rendering, the camera and touch. Keep that rectangle authoritative for picking and placement previews. Opening the Temple sample should show Stage with its inline kit. The full Builder and Stagehand should stay beside Stage when space permits.

Keep the Studio changes together, including new files `apps/studio/src/phone_stage.rs` and `apps/studio/src/tree/inline_layers.rs`. The integration checkout at `7e31bb0` included live `origin/main` at `98ee440` when checked. Run `node docs/coordination/check-main.mjs` before every new phase and before merging or releasing. If it fails, fetch and reconcile with the latest main before relying on earlier test results.

Rechecked the shared branch after the portable project update to `950ce15`. It contains GitHub main `98ee440`. The Studio library run with Rust 1.96.0 passed 445 tests, including `mobile_kit`, `mobile_temple` and `inline_layers`. Two ignored tests were left off and `attached_usb_picker` was filtered out. On an output-disabled phone browser retest kit paging, tap, drag to place, direct movement and axis transforms, pinch, resize, rotation, undo, panel replacement and extension disable. These local Studio edits do not update an existing Preview build.

## Renderer contract

Each desktop Stage has its own camera, fit state, ambient lighting, setup handles, layers, clean view and resolution. **Scenery → Split off a clean view** copies the active camera into an adjacent pane. Use Shift+H over that pane to restore controls or hover the upper right corner and click the eye. In **Scenery → This view’s resolution**, choose display quality, full resolution or Economy. Economy caps the render scale at 50% per axis while the display can still lower it under load. These choices are session-local. Selection, tools, snapping, project, evaluated light values and undo remain shared.

The [two-view exercise](../../apps/studio/release/test-stage-views.cjs) takes a fresh 1550 × 960 Chrome page running `?workspace=temple&inspect=motion`. It splits the Stage, reopens its controls, changes the second view's grid, ambient and resolution, then moves one new unpatched fixture from perspective and top views. Verify only X changes on each drag and both panels retain the same selected ID.

The mobile handoff shipped on the preview alias in `b71a4b690e55`. The [touch exercise](../../apps/studio/release/test-mobile-stage.cjs) uses a disposable Chromium context with touch, portrait 390 × 844 and landscape 844 × 390 at 2× device scale. Pass the loaded Temple page, a screenshot callback or undefined, and the base URL. It uses local Stagehand recipes only. This is browser emulation, with physical Android and iOS testing still open.

Verified against the preview with an inline kit tap and undo, paged box placement, overlapping object drag, X handle, pinch, split resize, screen rotation, Stagehand preview and Apply, undo, inline layer switching and extension-free Stage. A desktop check also passed direct drag, undo and Move, Rotate and Stretch. The native Studio run passed 454 tests with three ignored. When overlapping geometry is picked, the outlined object takes precedence for body dragging inside its projected faces. Taps retain the frontmost target.

Keep Stage::new, resize and paint signatures unchanged. Stage wiring should publish Builder geometry through Studio.scenery.model and increment scenery.generation for each geometry, texture or material change. Combine with viewer scenery upstream if both are visible. Camera and lighting changes need no generation bump.

Use scenery::Model with world-space metres, Y up, CCW, position/normal/UV/RGBA vertices. Part.textures[0] holds the RGBA albedo index. For cutouts set factors[2][2] to the alpha cutoff (typically 0.5), factors[2][3] to 0, factors[3][2] to 1 for two-sided cards. Set factors[1][3] to 0 to receive light. Blended glass does not cast. Supply white vertex colors unless tinting.

Confirmed Studio::builder_light(&self, id: &str) -> Option<f32>. Some(full degrees) uses rotated +Z, None uses rotated -Y. Studio.pose(j) supplies position, rotation and captured pixel color. Keep the existing pose and floor_y contract. No separate light feed required. Planning a shared sampler and depth atlas per Stage with up to 64 projected single-pixel fixtures. Keep multi-pixel emitters as visible pixels.

## Ready for integration checks

See [Stage shadow checks](atlas-check.md) for repeatable native depth readback, Chrome measurements and the capture-only spotlight contract.

Renderer edits in apps/studio/src/gpu.rs, scenery_gpu.rs and scenery.wgsl. Include both new files stage_lights.wgsl and stage_shadows.rs. No host or manifest changes. The Studio::builder_light implementation in construction.rs matches the requested interface.

The atlas uses one depth texture and one comparison sampler per Stage with scenery. A 2048 side gives 512 px tiles for up to 16 single-pixel fixtures and 256 px tiles thereafter. The first 64 emitting single-pixel fixtures project light and shadows. Overflow retains the prior unshadowed beam path. Multi-pixel fixtures retain sprites. Range is 24 m. Each pane keeps its own cache. New meshes and materials invalidate all tiles. For transform-only updates each pane checks both previous and current caster bounds against cached light projections, including dark lights. Each affected tile accumulates the projected bounds of every changed caster until the next draw. The viewport keeps the original light projection while the scissor limits both clearing and drawing to that region. Bounds crossing the projection origin use the entire tile. Untracked motion conservatively invalidates the atlas. Moving a light or changing its angle invalidates that tile. Camera or RGB changes at a fixed pose reuse depth. The linear comparison sampler clamps taps inside each tile.

Build coordinator verification

- Run the new projection, convention and tile tests in the Studio suite. Exercise actual WGPU creation on an available native adapter with `cargo test --locked -p atelier --lib validate_stage_pipelines -- --ignored`. Engine headless capture alone never creates Stage pipelines.
- Verify the source material for each perforated Builder surface is MASK with nonnegative cutoff and blend flag 0. A glass material retains blending and intentionally casts no opaque shadow.
- In an isolated capture, overlap red and blue spots on a floor and wall, move an alpha-tested card between them and check that each light independently passes through holes. Orbit, move one light and then remove the card. Confirm stale depth clears, lights disappear on blackout and return on release. Also check without scenery, 9 lights and 57 lights in desktop and WebGPU. Check preview pose and angle when a Stagehand draft differs from the authored document.
- Rust formatting and diff whitespace checks passed. No builds, test runs, visual or performance verification by this worker. No commits or deployments.

## Stage view modes

Each pane keeps its own view. Use the Stage selector or Scenery menu. With the pointer inside Stage, Alt+7 shows structural edges in Diagram, Alt+8 shows neutral Solid shading, Alt+9 shows Lighting and Alt+0 starts Presentation. Escape restores the previous editing view. Shift+H hides editing controls while keeping the current shading. The monitor split opens a lit presentation pane.

Diagram and Solid skip the light and shadow passes. Switching views preserves the camera, selection, commands and project. Move, Rotate and Scale remain icons in both tool strips. Hover reveals W, E and R. Dragging the body moves it directly when Drag to move is on. Dragging a handle uses the chosen transform.

The Chrome regression in release/test-stage-modes.cjs checks actual pipeline draws, including both panes together. The native atlas benchmark cycles modes before comparing depth with separately baked geometry.

## Browser graphics recovery

[Host recovery](../../apps/studio/src/host/recovery.rs) requests another WebGPU adapter and device on the first loss. During that request the canvas reports busy and the editor pauses input. Studio cancels in-progress pointer gestures, clears modifier state, and keeps the project, selection, undo stack, workspace, capture worker and pending Stagehand proposal in memory. A compatible device gets fresh UI pipelines, Stage renderers and submission counters. Old queue completions cannot stall a new frame. This path makes no save and issues no AI request.

If replacement fails, takes longer than eight seconds of active event-loop time, or the device drops again, Studio offers a portable file. Download it before reloading. Use **Projects → Open file** to recover the applied state. Pending proposals are omitted and chat requires an explicit choice. Locked Perform sessions still restrict export. This fallback requires a responsive page and WASM runtime. It cannot recover a terminated tab or guarantee that a broken driver will render a new session.

In a disposable Chrome profile run `node --test --test-name-pattern=Device release/workspace.test.cjs` from the built Studio package source. [The browser test](../../apps/studio/release/test-device-recovery.cjs) destroys the page’s actual device, counts submissions on its replacement, waits for GPU completion, and switches between Original and Preview before a second loss. It verifies both chat choices and reopens the resulting archive. Companion tests simulate null and stalled adapter requests. Normal browser tests continue to flag unexpected losses, even when a replacement succeeds.
