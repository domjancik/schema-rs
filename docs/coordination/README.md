# Studio integration workspace

Before starting a work phase and again before merge or release, run `node docs/coordination/check-main.mjs` from the integration checkout. It checks the live GitHub main revision against HEAD without changing the workspace. If behind, fetch and integrate origin/main with the branch owner, preserve pending work, and rerun the checks. A network failure leaves the revision unverified.

Preview deployment checks this automatically before compilation and again before upload. The preview alias switch checks the target commit and checkout before assignment. Use `node docs/coordination/check-main.mjs FULL_COMMIT_SHA` to check an existing package, including a rollback candidate. A stale build requires reconciliation and a fresh build. Local packaging, dry-run alias inspection and offline tests remain independent of GitHub access. The work-phase and merge checks are still manual.

Studio is integrating inline Stack layers and the mobile Stage extension shelf here. The phone workspace owns panel placement and gesture routing. Builder owns the kit and scene tools. Reuse the same placement and transform actions in the panel and the inline kit. Retest Temple in portrait and landscape with output disabled before publishing. See [Studio handoff](gpu.md).

[Release notes](releases.md) · [Verification checklist](verification.md) · [Roadmap and acceptance gates](../studio-integration-plan.md) · [Scene](scene.md) · [GPU](gpu.md) · [Stagehand](stagehand.md) · [Sharing](hosting.md)

Branch `codex/native-studio-tools` builds on unified workspace revision `271431c`. Keep the existing Temple web app available while these gates are open. The [testing site](https://schema-temple-builder-studio-preview.vercel.app/) follows verified checkpoints. [Version metadata](https://schema-temple-builder-studio-preview.vercel.app/version.json) identifies the exact source and artifact.

## Terms and decisions

- **Studio** owns the document, focus, selection and history. The engine owns validation, evaluation and project data. One accepted change publishes one document revision. A draft and a captured frame are never additional authoritative documents.
- **Scene** is the engine's generic hierarchy. **Parenting** attaches any node under another node. Poses are local metres, turns and scale, resolved to world space. The inspector displays degrees. Stable fixture identifiers join stacks, markers and scene nodes.
- **Stage** is the WGPU view. **Builder** contributes an editable kit and gizmos. **Temple** is a sample and a set of cutout materials. **Stagehand** is the assistant previously called Commander. The hosted access adapter retains legacy environment names to keep existing invites usable.
- **Share** creates a hosted version of the project. An editor link grants write access to that project only. An AI invite grants a separate capability. Keep either secret out of logs, commits and exports.
- Extensions are trusted Rust modules registered at compile time. Keep the engine independent of kit assets and HTTP services. The desktop app and browser use the same Rust panels. Storage and online transports vary by host.

## Testing a checkpoint

Open the preview on a desktop browser with WebGPU. Use `?workspace=studio` to start from ordinary Studio or `?workspace=build` for the tool layout without Temple. On desktop set the environment variable `workspace=temple` before launching Studio. Keep transport stopped. Open panels again through Widgets. In a desktop Stage header with enough room, a compatible scene also offers its enabled object editor when that panel is closed. Select Builder to open it alongside Stage. Pin the split to keep it. Closing or reopening the editor leaves project history unchanged.

1. Drag a door, column and spotlight onto Stage. Select the lamp, adjust its cone and rotation, and check Stack follows. Parent it to the door and move the door. Undo once.
2. Use Blue wash. Compare Original, Apply, Undo and Redo. Inspect evaluated light colors. Try a growing sphere and refine it. The local vocabulary is limited. Hosted plans require invite and deployment configuration.
3. Create a share and copy the edit link. Reopen in another browser, edit and save. A stale writer must keep local work. Use a view link to verify read-only access to that shared record.
4. Run the native library tests and ignored validate_stage_pipelines test. Browser harnesses can call [exerciseTools](../../apps/studio/release/test-tools.cjs) on an initialized 1550×960 Chrome Playwright page with `?workspace=temple&inspect=1`.

## Handoffs

### Opening a parameter from another panel

The shared Stagehand package is `schema-stagehand` 0.1.0, introduced in `f3c18c0` and included in Temple Preview `65b103e`. Interaction owns the composer, slash discovery, conversational components and transcript actions. Studio owns navigation and validates destinations against the active document.

Use `Studio::reveal_parameter(&reference, destination)` with the exact `schema_rs::parameters::ParameterRef { instance, parameter }` from a live descriptor. A label, row number or block ID alone cannot identify an exposed parameter. The Studio adapter accepts `crate::instruments::ParameterDestination` with these choices.

* Stack opens the source block, including nested drivers. Inspector opens the owner that exposes the parameter. The current descriptor supplies the fixture and zero-based layer.
* Surface uses the tab root ID, widget node ID and axis key (`Target`, `X` or `Y`). The stored binding must still match. Multiple matching controls are separate choices.

Generate choices locally and invoke them on a user click. Keep raw menu actions out of planner responses. A missing reference, changed binding or pending Stagehand edit requires a fresh choice. Opening an existing control must leave the project, output state and undo depth unchanged.

### Stagehand spatial requests

Temple Builder owns the grid, placement bounds, light targeting, package integration, invite gate and Preview release. Stagehand Interaction owns conversational refinement, validation recovery and tests for large proposals. Keep one disposable proposal and one Studio history entry per Apply. Coordinate shared record changes in [the provider packages](../../extensions/README.md).

When the client advertises `context.aimAt`, a light or addLight action may supply a world point in metres as `aimAt` instead of a rotation. Studio resolves it once using the final fixture convention. It creates no persistent tracking relationship. `beamDirection` describes the authored fixture before animation. With Builder enabled, `grid.floorY` is the ground level and `grid.planeY` already includes the elevation. Visible modules expose approximate world placement bounds where measurements are available. These bounds describe the placement envelope, including openings.

For a regression check, place a raised box, put four lamps on the ground around it, then aim all four at its center. Check the direction of each lamp in a follow-up and undo the whole edit. The browser scenario in [test-world-aim.cjs](../../apps/studio/release/test-world-aim.cjs) intercepts only the planner. The native test also covers an elevated placement grid and legacy fixtures.

### Extension activation

In Commands, search for **Manage extensions**, or open the display percentage menu at the bottom and choose **Manage extensions**. These switches last for the session. A disabled panel retains its place and offers to re-enable the tool. Disabling Builder removes its Stage meshes and kit actions, including Stagehand's geometry tools. Lighting and generic fixture actions remain available. Switching off Stagehand drops pending work. Applied edits and saved conversation data remain in the project. Share can pause only after a pending transfer finishes.

For repeatable launches pass the `extensions` browser query parameter or native environment variable. Values are `none` or a comma-separated list drawn from `builder,stagehand,sharing`. Omission enables all compatible modules. Use `workspace=build` for the panel layout without loading Temple. For example, [Stagehand with standard fixtures](https://schema-temple-builder-studio-preview.vercel.app/?workspace=build&extensions=stagehand) runs without Builder and Share.

The [activation registry](../../crates/studio-extensions/README.md) and [Studio adapter](../../apps/studio/src/extensions.rs) accept trusted compiled providers only. The registry checks platform support, host API ranges, unique names and commands, dependencies and project data versions. An incompatible partition stays intact with its tools suspended. The test Notes provider exercises discovery and dispatch. Extra panel launchers are searchable but have no persistent shortcut bindings yet. [Chrome activation checks](../../apps/studio/release/test-extensions.cjs) cover the four configurations, offline local edits and geometry remount without adding a history entry.

Use this directory as the open record. Before concurrent work, agree on one owner per file group and publish interface changes here. Link decisions to executable tests. Record failures and remaining gates separately from proposals. Do not copy private conversations or token-bearing links.

The engine lane owns scene validation and codecs. Studio dispatches authoring transactions and the shared engine session owns history. Stage owns GPU resources. Builder owns kit and input. Stagehand owns proposed edits. Hosting owns access and revision persistence. A single release owner assembles a clean commit via `apps/studio/release/preview.mjs`, verifies the deployment record, updates only the testing alias and checks anonymous access. Roll back by reassigning that alias to the previous verified deployment. Never promote a preview to production as part of this flow.

Preview 22c6e11 includes Classic bookmark recovery as an independent copy. See the [verification matrix](verification.md) for import limits and the [renderer comparison](render-comparison.md) for single-machine measurements. The hosted report endpoint is disabled on this Preview. Share chat only and Copy transcript remain available.

Run the report consent and chat-free copy journey against a disposable store with both hardware Chrome and SwiftShader. In run 52824272529 the test read the copy before the third project request arrived. The test now waits for each project response and subsequent Studio frames before inspecting history. Recheck that the original history retains the opted-in chat, the copy contains no chat or original credential, and a recipient without an invite can save.

Open gates include separately loadable providers, independent device performance measurements and live hosted AI. Treat the release as a capture-only pilot.
