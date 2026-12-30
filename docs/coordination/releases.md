# Studio pilot release notes

## Temple Preview 0.4.1-preview+22c6e11d3f5c.1083c1e0269b

Use the [public Temple Preview](https://schema-temple-builder-studio-preview.vercel.app/?workspace=temple) for testing. This link opens the sample without a project credential or an AI invite. Use Share in Studio to send edits. On 30 December 2026 the public alias returned the matching version without sign-in. Vercel required authentication on both deployment-specific URLs.

Temple Builder integration owns rollback for this capture-only pilot. Engine and Studio both use [22c6e11](https://github.com/domjancik/schema-rs/commit/22c6e11d3f5c6d214ed327d5db251a7bcc069b8b). Builder and Stagehand are bundled packages at 0.1.0 with state schema 1. The project folder uses version 1 and the engine bundle uses version 2. The sample is Midburn Temple Apex with nine physical lamps and six virtual helpers. No hardware output is authorized by this record.

| Check | Evidence and limits |
| --- | --- |
| Authoring and extensions | The local candidate passed 623 native tests with six ignored, plus 157 browser and service checks. See [G1–G9 and G11–G13](verification.md) for individual cases. Later CI exposed a timing failure in the chat-free copy test. The fix is in [PR 29](https://github.com/domjancik/schema-rs/pull/29). |
| G7 transfer | [Offline handoffs](verification.md#desktop-to-offline-browser-and-back) from all three desktop packages retained all 27 files in a Chrome round trip and reopened without installed assets on Windows. [PR 31](https://github.com/domjancik/schema-rs/pull/31) adds the three-platform receiver matrix. Check each receiver separately. |
| G10 rendering | [Two matched views](render-comparison.md) verified lamp inputs and camera projections. On NVIDIA Lovelace, Chrome 159, 812 × 562, the 57-light drag measured a median 11.5 ms interval and redrew 2.41% of tiles. This single-device measurement cannot establish performance on other GPUs. |
| G12 sharing and AI | Share chat only and Copy transcript are available. Developer reports are disabled on this host. The local invite test uses a simulated planner. No paid provider response or real handset acceptance is claimed. |

The [candidate deployment](https://schema-temple-builder-90ko0vnqf-domjanciks-projects.vercel.app) uses worker `9a72f1a20c4f` and WASM SHA-256 `89ff962c007dc042d524814bb1884728cc5dfc610b070058f06e22c6d311e1b9`. The [prior deployment](https://schema-temple-builder-2t73yupx2-domjanciks-projects.vercel.app) at 3d8a57ec6f08 uses worker `0372ed7613d4`. Local Chrome installed both packaged workers in sequence. The prior build opened the candidate save with its door, lighting and conversation unchanged. Returning to the candidate retained the local files offline. Follow the [rollback procedure](hosting.md) before changing the alias.

This rollout covers the Preview reader and independent copies only. Keep existing Classic links and writers available. Production cutover, retirement of the old writer and publication of downloadable desktop builds remain separate decisions.

## Desktop capture downloads

Run `node apps/studio/release/desktop-preview.mjs` from a clean checkout for a local build. The script prints the verified archive path and leaves the checksum and version beside it. Windows uses ZIP. Linux x64 and macOS arm64 use tar.gz so launchers keep their executable permissions.

On a branch with the updated Studio workspace workflow, manual runs can opt into seven-day GitHub Actions downloads with `retain_preview`. Leave this off for routine checks. Enabling it makes the tested binaries available to users who can download artifacts from this public repository. There is no release tag, installer or automatic update. A platform artifact means its own extracted package passed. Check the separate receiver job for cross-platform handoff results.

Extract the outer Actions ZIP first. Compare the inner archive with `SHA256SUMS` using `Get-FileHash` on Windows, `shasum -a 256 -c SHA256SUMS` on macOS or `sha256sum -c SHA256SUMS` on Linux. Compare the commit in `version.json` with the workflow revision. Extract into a new writable directory. Open Temple launches the sample, Open Builder launches the blank layout, and Schema-Studio launches regular Studio. Preserve the previous saves folder.

## Temple Preview checkpoints through d1a71d0

| Source | What to try | Evidence |
| --- | --- | --- |
| b9545a0 | Watch the symbol during a cold load. Copy a completed Stagehand conversation. | Public Chrome checked stalled transfers, first presentation and recovery. Simulated repair and masked transcript tests passed. |
| a2337ae | Use `/parameters` on an exposed number, adjust it, then use `/generate` on the stack. Apply, undo and redo. | Public Chrome verified the combined edit and navigation to the new Surface. One simulated 65-action request used two provider responses and one undo. The prior build reopened a saved project, then the candidate restored it offline. |
| d1a71d0 | Choose a fixture and block. Type `/sample 2 9` or `/trace 2 9` and select a time in the card. | Packaged Temple in Chrome showed nine steps. Scrubbing with AI selected made no API requests or edits. The phone-width copy dialog handled a denied clipboard and offered a Markdown download. |

Sample time is relative to an offline evaluation. The card follows the selected fixture, layer, block and displayed revision. Rerun after changing the selection or switching between the original and proposed scene. Trace ranges are independent. A gap indicates a missing value.

The browser cannot choose the hosted provider. [Planner configuration](../../apps/studio/STAGEHAND.md) documents the separate loopback route. The local Codex isolation probe stopped before sending a model turn. The hosted package contains the provider router and excludes the local planner and Codex adapter. Validation repairs use additional invite requests. These checks used simulated model responses and capture-only projects.

## 2026-12-30 · Temple Preview and navigation

Temple Preview `65b103ee7d52.029e7cf7025a` includes main `845797e`. Browser checks on the public alias confirmed anonymous startup, chat review, enabled invitation controls and denial of same-origin requests lacking an invite or administrator code. The four-lamp targeting exercise used a simulated planner. It verified the beam directions from the next request and restored the original fixture count with one undo. No paid provider call was made.

The Windows and Linux x64 jobs in [desktop run 52778448002](https://github.com/domjancik/schema-rs/actions/runs/52778448002) exported synthetic projects. Both opened independently on the Windows receiver at `514f42f` built without bundled Temple assets. Each restored 883 triangles and three textures. The receiver checked chat omission, retained opaque data, kept the map out of playback, refined nine linked lamps and undid the change. Output was disabled. This evidence covers those two source platforms only.

The navigation build `514f42f` passed 574 native tests with six ignored, 16 browser instrument tests and the 100-test browser and cloud suite after the recovery test waited for Studio’s confirmation state. Chrome exported a paired door to the capture-only Windows ZIP. After the native edit Chrome reopened it offline with both child lamps moved and all other fixture poses unchanged.

Chrome 159.0.8154.113 on NVIDIA Lovelace tested the packaged `65b103e` site at 1550 × 960. Both cameras, caster motion, undo and offline depth checks passed. Median frame times in milliseconds over 32 samples are below. The separate compact SwiftShader run completed only the nine-light case before interruption.

| Lights | Shadow tile | Initial | Front | Drag | Redrawn area during motion |
|---|---|---|---|---|---|
| 9 | 512 | 10.00 | 10.00 | 10.10 | 2.02% |
| 21 | 256 | 10.05 | 10.00 | 10.40 | 2.19% |
| 57 | 256 | 10.00 | 10.05 | 18.80 | 2.41% |

The Temple Builder site has two entry points in the integrated deployment. The root serves the Rust Studio using WASM and WebGPU. The classic editor at `/classic.html` and its original `/api/cloud` remain available to readers of older projects and for issuing invites. When the new store cannot find a project, the production client forwards its fragment to the classic editor on the same origin. Do not treat that fallback as a format converter. Preview URLs use the new store only.

## Preview b90c82ef18fa

[Open Temple](https://schema-temple-builder-studio-preview.vercel.app/?workspace=temple) · [Check version](https://schema-temple-builder-studio-preview.vercel.app/version.json)

The public test alias serves `b90c82ef18fa.e599f45eaf69` after the merges of #11 and #12. The previous Preview is `5df52c532c69.f1c7ea34f0e6`. Production remained on `30095a4983ef.5b3bf2a9f24f`. Standard Studio Preview opens Studio. The Temple deployment sets `SCHEMA_TEMPLE_DEFAULT=1` at build time. Explicit workspace links continue to work.

Chrome verified the public alias without sign-in. Select a light on Stage and edit **Cone °** below the Builder rotation fields. The browser check set it to 47°. Stagehand review actions stay above the composer and mode and scope controls sit below it. The test refined nine pulse clocks, preserved block IDs and unknown data, undid the change and verified conversation export defaults. No live AI call or hardware output was used.

The offline restart check can observe the old history count before Apply finishes. Waiting for the command count to increase and then asserting exactly one new command confirmed the edit, independent export and undo. Full-size Windows SwiftShader lost its graphics device repeatedly on this revision. [PR #13](https://github.com/domjancik/schema-rs/pull/13) tests a separate fix.

## Preview 5df52c532c69

[Open Temple](https://schema-temple-builder-studio-preview.vercel.app/?workspace=temple) · [Browser storage](hosting.md#browser-storage-limits) · [Pulse refinement](graph.md#refining-a-managed-effect)

The public alias moved from `bf678d4f27d2.13e8764c1e63` to `5df52c532c69.f1c7ea34f0e6` after checking live main `98ee440`. The intermediate build `39cb2abdc4d2` fixed pulse refinement but still failed Save + Export after undo. Its recovery write would have brought the local rows to 5,534,899 characters. The new version compresses on quota errors. The prior build reopened an ordinary save during the rollback test. Compressed browser rows require this release or later.

556 active native tests passed at the refinement change, five ignored. The subsequent save change is browser-only. All 96 browser and service tests passed. The Windows receiver built without Temple assets preserved the unknown labels, binary palette, door, lamp and managed effects through a chat-free export and pulse refinement. A corrupted palette failed by filename. Both Windows launchers presented frames. Chrome reopened the Windows parent edit with both lights moved offline. Capture ZIP SHA-256 `dbb8fb63bd9cac0768c1cb4767cd3f9bf569e26e84de2c92cb3953021c2c0e0b`.

On the public alias, Chrome refined all nine clock periods without changing the other block data. Undo restored every stack. The recovery row used 461,834 characters instead of 2,313,726. The unavailable extension survived, destructive editing stayed blocked and chat was excluded again after the single opted-in export.

## Preview bf678d4f27d2

[Open Temple](https://schema-temple-builder-studio-preview.vercel.app/?workspace=temple) · [Panel review script](../../apps/studio/release/test-stagehand-panel.cjs) · [Shadow checks](atlas-check.md)

Stagehand shows messages in chronological order with a bottom editor and icon controls. On a phone tap the sliders icon in the Stagehand panel for access and targeting. Expand the change list to see affected lights. Compare Original and Preview, then Apply or Discard. The public preview moved from `6e83675cbb14.e82b4b08730b` to `bf678d4f27d2.13e8764c1e63` with live main `98ee440`. Production remains unchanged.

555 native tests passed with five ignored. All 95 browser and service tests passed. Chrome checked 1550 × 960 and simulated 390 × 844, fixed composer and review actions, the first visible changes, a single Apply and follow-up cancellation. The alias passed a further check of composer position, disclosure, cancellation and a simulated 56-input proposal with two separate undos. Both Windows capture launchers presented frames from the extracted package. No live model, physical handset or hardware output was used.

## Preview 6e83675cbb14

[Open Temple](https://schema-temple-builder-studio-preview.vercel.app/?workspace=temple) · [Stagehand inspection](stagehand.md)

The preview moved from `4060ad98c9f9.4e57e5bc5418` to `6e83675cbb14.e82b4b08730b` after checking live main `98ee440`. Stagehand can inspect up to 256 nodes per layer within the request size budget and look up a block with its parent and drivers.

554 native tests passed with five ignored. All 57 service and switch checks and 19 Stagehand browser checks passed. Chrome on the public alias verified a 56-input graph, editing the last input and undoing the two edits separately. Model replies were simulated.

## Preview 4060ad98c9f9

[Open Temple](https://schema-temple-builder-studio-preview.vercel.app/?workspace=temple) · [Driver replacement](graph.md)

Stagehand now keeps the existing scalar or per-axis mapping when reconnecting a property. The new driver receives fresh IDs. Explicit disconnection removes the mapping. The public preview changed from `10a27de264ef.e5719d2e7f0e` to `4060ad98c9f9.4e57e5bc5418`. The switch checked the release checkout and candidate against live main `98ee440` and verified production stayed unchanged.

The Chrome driver regression failed on 10a27de with a missing range and passed on the new package and anonymous public preview. It compares the full exported lighting content after Apply and undo. The proposal is deterministic and intercepted locally. Native tests include reversed and fixed position axes, inspection and stale IDs. The independent native run passed 552 tests with five ignored after one missing HTTP response in the paired API test during compilation. The completed browser and hosted suite passed 92 checks. Five alias checks passed separately.

The Windows x64 capture package at `cac7731c4290` includes the browser regression test commit over the same Rust implementation. Both launchers rendered. ZIP SHA-256 is `2d67886f8b6702fa05ecd028ed430d47f0147efc34882ae5fed3627d7175c424`.

## Preview 10a27de264ef

[Open Temple](https://schema-temple-builder-studio-preview.vercel.app/?workspace=temple) · [First-save recovery](hosting.md#when-a-save-reply-is-lost)

The browser now checks for a lost first publication using a temporary receipt. The public preview moved from `424e7bae3dee` to `6d2dc1f69a9e` and then `10a27de264ef.e5719d2e7f0e` with guarded alias changes. Production stayed unchanged. The Windows package is unaffected.

On 6d2dc1f, nine Chrome sharing journeys passed with disposable storage. The single and multipart interrupted creations passed on SwiftShader in a fresh browser after an earlier device loss during compilation. The 2,101,324-byte geometry file came back unchanged. The packaged upgrade, rollback and offline restore passed against 424e7ba. Two live projects exposed HTTP 500 responses on a stale save and a recovery read. The browser code and WASM are byte-identical on 10a27de. Its handler retries interrupted storage reads, leaving revision conflicts and writes single-attempt. Use 424e7ba for a rollback that predates the new receipt protocol.

On 10a27de, 54 hosted and deployment tests passed. A third synthetic project passed the live handoff including a deliberately lost create response, edit, stale writer, viewer, snapshot and fresh editor. All three samples remain in the preview store. See [live evidence](hosting.md#live-preview-handoff). No hardware output, AI call or customer project was used.

## Preview 424e7bae3dee

[Open Temple](https://schema-temple-builder-studio-preview.vercel.app/?workspace=temple) · [Lost save replies](hosting.md#when-a-save-reply-is-lost)

The browser checks the current revision and editing permission after an ambiguous save or link replacement. It keeps local edits, avoids a duplicate write and offers a read-only comparison when the shared version has advanced. This change affects browser transport only. The Windows package below remains current.

The guarded alias switch moved the public preview to `424e7bae3dee.b8a6696b7936` from rollback target `769d971daabb.f25076c4dd5a`. Production remained unchanged. Seven Chrome sharing journeys passed on the package, plus 50 hosted handler and alias checks. Chrome upgraded, saved, rolled back, reopened and restored the candidate offline. The public alias passed the truncated save and rotation tests with disposable storage. No customer projects or production credentials were used.

## Preview 769d971daabb

[Open Temple](https://schema-temple-builder-studio-preview.vercel.app/?workspace=temple) · [Touch verification](verification.md#finger-selection-and-mobile-editing)

Finger drags now reach Stage box, circle and lasso selection. The public preview changed from `7bad1bd6c1ec.82273ea03b19` to `769d971daabb.f25076c4dd5a` through the guarded preview switch. Production stayed on its existing deployment. The previous preview is the rollback target.

The native library passed 550 tests with five ignored. The packaged site and hosted handlers passed 84 checks. A separate anonymous Chrome phone emulation on the public preview selected exactly six, six and seven projected lamps for three example paths, with no camera or history change. The stalled-save check on the same URL recovered accepted graphs and chat offline with intercepted storage. No real project was written. Both Windows launchers presented frames. The capture-only x64 ZIP SHA-256 is `19dc158c66f3520b33a93f8e05507909c85bc2993acdd9d179bb97b192f1afcd`.

## Preview 7bad1bd6c1ec

[Open Temple](https://schema-temple-builder-studio-preview.vercel.app/?workspace=temple) · [Version metadata](https://schema-temple-builder-studio-preview.vercel.app/version.json) · [Recovery instructions](hosting.md#browser-recovery) · [Shadow measurements](atlas-check.md#capture-preview-7bad1bd)

This build excludes discarded prompts and their follow-up answers from new history entries and later planner requests. It keeps an active proposal available for refinement until Apply or Cancel. Older shared versions and previously transmitted prompts are unchanged.

The public preview passed the stalled upload check using an intercepted server response and an independent offline recipient. The packaged site passed 83 browser and cloud tests. Windows passed 550 Studio library tests with five ignored. The matching local Windows archive passed both launchers, headless capture, the output guard and the offline two-light edit round trip. SHA-256 `4c885d249f7f2881e35af20282099ae9cd718fd4411afcfb85f7634f4fa33a23`.

Preview deployment `schema-temple-builder-6wsmf2up0-domjanciks-projects.vercel.app`. Previous preview `schema-temple-builder-bl5hf8kfe-domjanciks-projects.vercel.app` at 28db0d2. Production remained at 30095a4. Hosted AI has no test branch credentials. The planner tests used a simulated model.

## Checkpoints

| Revision | Change | Verification |
| --- | --- | --- |
| 271431c | Unified workspace baseline | Public test alias and version metadata |
| 9c21839 | First integrated Rust workspace | Drag door, column, spotlight, blue wash, undo and redo in Chrome |
| 9fb6412 | Same-tab link handling | Found a false conflict when opening a stored version |
| 41b9083 | Compare storage revisions around reads | Anonymous create, navigate away, open editor link, add a column, save, reopen and check geometry |

## Deployment contract

The preview assembler passes the clean commit as `SCHEMA_PREVIEW_REVISION` to Cargo. The Studio engine adapter watches this value to invalidate generated code when worktrees share a target directory. This avoids packaging a stale adapter when source timestamps predate a build from another checkout.

Build from a clean revision. The preview assembler stages only Studio's public allowlist and the project and Stagehand services. Check the revision and artifact hash in `version.json`. Move only the test alias until a separate production release is requested. Every candidate needs an actual browser test. A successful API response cannot establish that the reopened project rendered.

For the Temple site keep the same verified Studio artifact. Add the classic builder from the isolated capture-only release package under its separate HTML entry point. Include the existing classic Studio files under `/studio`, the cloud handler, its cue schema and policy module. Never copy a linked worktree wholesale. Deploy with the production environment and skip alias assignment until ready. Verify the project ID and candidate status before promotion. Restore the prior production deployment by its immutable URL if either editor fails. The pre-integration rollback deployment is `schema-temple-builder-8yo4yzqpw-domjanciks-projects.vercel.app`.

## Editing and interaction

The Stagehand panel keeps the editor in place while composing. Enter submits, Shift+Enter creates a line and Escape returns to Stage. The Builder grid uses the same 60, 30 or 15 cm step as placement. Preview a drop on the active build plane, or switch to Free. Live marker colors follow captured light and blackout. The selected beam indicates the authored optical axis.

## Stage shortcuts

Drag an object to move it in any gizmo mode. Turn off **Drag to move** to orbit over objects while keeping the handles active. Right-drag pans. Choose the gizmo with the toolbar icons, W/E/R, the wheel over a tool, or Alt+wheel over Stage. Plain wheel over the scene zooms. Drag a colored stem or its end to constrain the edit to one axis. Rotate follows the tangent. For Box and Open box, Stretch adjusts one dimension along the object's local axes. Mesh preview stays transient until release, which commits one undoable change.

Use Shift+H to hide or restore overlays. Escape also restores a clean view. With the Stage or Builder focused, W moves, E rotates, and R scales eligible objects. Alt+1 through Alt+6 toggle the grid, lamp markers, helpers, labels, guides and gizmos respectively. The small Stage uses a layers menu when the entire strip cannot fit. Delete or Backspace on a selected object operates on that object. Deleting the last object does not target the underlying lamp.

## Lighting

Stage's Ambient menu changes only the workspace. Off removes environment illumination. Builder's grid has its own visibility switch, so placement guides can stay visible in the dark. Low is the working default and Day is useful for layout. Material emission and the editor's selection marks remain visible. The spot renderer uses distance attenuation, cone falloff, filtered shadow comparisons, and highlight compression. It is an artistic preview without measured luminaire photometry, indirect bounce or calibrated exposure.

## Classic import preview

Studio test alias version `0.4.1-preview+7ed443323a9d.de30275f8f1d` includes the Classic file reader described in [scene](scene.md). Production stays on `30095a4983ef`. Chrome ran release/test-classic.cjs on a synthetic document based on Classic's public temple.json. Two modules and nine lamps loaded with l-002 selected. Showing originals changed 10 triangles to 24. A conflicting layout left 24 intact and the 4,399,979-byte portable archive reopened with 24. The report and custom metadata survived, and the test token and conversation were excluded. The separate hosted handoff check used the prior preview and is documented in [hosting](hosting.md).

## Portable Temple kit

Test alias `0.4.1-preview+264a00cb9fdb.1195394ec2eb` passed the [offline transfer](scene.md#offline-transfer-without-an-installed-temple-mesh) against local project-only build `81219c2519bf.fa98db2c92d5`. Chrome returned a 4,478,029-byte archive with matching conversation, resource and lighting content digests. Native Studio had 465 passing tests and five ignored. Production remained on `30095a4983ef`.

## Extension compatibility

The test alias at `0.4.1-preview+384e76cba1fc.d4425447a014` passed [the Chrome compatibility check](../../apps/studio/release/test-opaque.cjs) with an unknown vendor record and a version 9 Stagehand conversation. Chrome confirmed deletion was refused, the original data was preserved, and the private and opted-in copies differed as requested. The offline transfer test also passed with a readable conversation. Native Studio passed 467 tests with five ignored. All seven cloud project tests passed against disposable storage. Production stayed at `30095a4983ef`.

## Graphics startup and repeatable browser checks

The public test alias at `0.4.1-preview+6429ffee9db3.e74d72256fce` passed the Chrome door, column, light and Stagehand edit exercise. Returning no WebGPU adapter left an actionable message visible. Production remained on `30095a4983ef`. Native Studio passed 467 tests with five ignored. The separate Stage shadow readback test passed on the RTX 4070 Laptop GPU with 9, 21 and 57 lights.

Run `node --test release/workspace.test.cjs` in apps/studio with Chrome and playwright-core available. The default uses web/. Set `STUDIO_TEST_SITE` to the packaged site directory to check that artifact. A live device failure fails the test even if input controls still respond. The three tests passed on the packaged Windows Chrome hardware path. No cloud API requests are allowed in these profiles.

For software adapter diagnostics set `STUDIO_TEST_SWIFTSHADER=1`. SwiftShader lost its device during a full desktop Temple render on the Windows test machine, including when stationary. Lower resolution and Vello CPU preparation did not resolve it. A preview build with CPU preparation was discarded. Linux makes Mesa Vulkan available. Chrome reported SwiftShader for all five devices during [the passing workspace run](https://github.com/domjancik/schema-rs/actions/runs/52627361649). Check the adapter diagnostics on each run and keep hardware verification.

## Offline transfer between machines

The native `offline_temple_round_trip` test exports an applied blue wash and a door with a child lamp. Core Studio loads the file with both providers off, moves the door two metres along X and the lamp one metre along Y, uses Save copy, reloads and exports with chat enabled. Set `STUDIO_TEST_TRANSFER_FILE` to a new absolute filename to keep the synthetic export.

The Windows reference in `apps/studio/release/windows-transfer.gz` is that export with the base64 kit replaced by `@TEMPLE@` before gzip compression. Run `node apps/studio/release/test-transfer.cjs <new-file>` to restore and verify all original bytes. Set `STUDIO_TEST_WINDOWS_COPY` to the restored absolute path when running the native test on another machine. CI compares the scene and stacks with a fresh local authoring run. The packaged browser test opens the same file offline, checks the evaluated wash and lamp position, then verifies hashes on re-export.

## Recovering applied edits after graphics loss

Preview [92a266c](https://schema-temple-builder-gept6f02x-domjanciks-projects.vercel.app) keeps the Stage and Builder transform controls icon-only. Hover for W, E and R. Direct dragging moves the object independently of the active handle mode.

If WebGPU reports a lost device while editing, download a local project before reloading. Open it via Projects → Open file. Conversation history requires a fresh opt-in. Pending drafts stay out of the file and recovery never updates the shared link. Recovery depends on the tab and WASM runtime staying alive.

Verified with a real Chrome device destroyed in an isolated page after placing a column and applying a Stagehand wash. Both local and preview runs restored the edited geometry. The workspace suite checks project bytes, conversation inclusion, draft exclusion and a synthetic session token. Native tests passed with 467 successes and five ignored.

## Selected block drivers

[f2ad55b](https://schema-temple-builder-2f4w9ceh3-domjanciks-projects.vercel.app) adds driver attachment, range edits and removal to Stagehand. [Try the local sequence](stagehand.md#numeric-drivers). Chrome verified the applied four-second wave and the original Multiply tree after undo using exported projects from the preview alias. Hosted planning tests used a provider double. Production remains unchanged.

## Independent Stage views

[6bc9885](https://schema-temple-builder-1ro2yqkae-domjanciks-projects.vercel.app) separated camera settings, layers, ambient and render resolution. [ba7a83f](https://schema-temple-builder-m40q18te9-domjanciks-projects.vercel.app) adds **Scenery → Split off a clean view** and skips empty geometry draws. Both versions passed the shared-lamp test on the preview alias using Chrome on Windows. The second version passed 470 native tests with five ignored. See [Stage controls and test procedure](gpu.md#renderer-contract).

## Temple edge snapping

[40b7a95](https://schema-temple-builder-iqq5ghtzh-domjanciks-projects.vercel.app) keeps icon-only transform buttons in Stage and Builder. Hover for the name and shortcut. Choose **Builder → Snap → Edges** and drag a module from the kit or by its body. Parallel base edges on the same level can align within 20 cm. A mint dot marks contact. Handles stay axis-constrained. Snapping leaves rotation and parenting unchanged.

The native suite passed 471 tests with five ignored. In Windows Chrome, `test-builder-edges.cjs` placed an off-grid column and snapped a door to each side on the shared preview. The exported centers were 1.20 m apart. Earlier [Linux verification](https://github.com/domjancik/schema-rs/actions/runs/52630972378) opened a Windows export in native Studio and offline Chrome and passed device-loss recovery.

## Rows and rings

[c05e56c](https://schema-temple-builder-eabuaqtkj-domjanciks-projects.vercel.app) adds [Repeat](scene.md#repeat-an-assembly) to Builder and Hierarchy. All 472 active Windows native tests passed, including a four-door ring with child lights, portable reopen, undo and redo. Five tests were ignored. Chrome on the public preview placed a four-column ring, undid the ring and exported five columns 1.3 m apart along negative Z. All three Builder exercises in workspace.test.cjs passed locally on NVIDIA hardware.

## Search and reuse

[7ad99cf](https://schema-temple-builder-93dtg52ub-domjanciks-projects.vercel.app) adds the [live project library](scene.md#reuse-project-assemblies). All 473 active Windows native tests passed with five ignored, including a rotated parent, a door with a child light, a detached copy and one-step undo. Four Builder browser exercises passed on NVIDIA hardware. On the preview alias Chrome searched for “pillar”, placed a tall column, dragged a project copy and checked both exported X positions (−2.4 and 2.4 m). The earlier [split-view workflow](https://github.com/domjancik/schema-rs/actions/runs/52632377809) passed on Linux.

## Embedded GLB modules

[14569a2](https://schema-temple-builder-7e60gktke-domjanciks-projects.vercel.app) adds [GLB import](scene.md#import-a-glb-module). All 474 active Windows native tests passed with five ignored. Chrome on the shared alias imported Steps.glb, dragged a second instance, checked the exported source bytes and reopened both instances offline (384 triangles). The five Builder workspace tests passed on Windows Chrome. Running `test-recovery.cjs` with `{glb:true}` on loopback preserved the imported resource through edit-link reopen, save and version recovery as an independent copy. This used the project handler with disposable storage. No live Blob write or non-Windows native file picker was tested.

## Large shared projects

[3e88872](https://schema-temple-builder-ln1ulpywn-domjanciks-projects.vercel.app) adds [multipart resource sharing](hosting.md#large-project-resources). Windows native passed 475 tests with five ignored, including an 8 MiB codec round trip and truncated-input rejection. Nine Node project-handler tests passed. Chrome on the public preview used the real handler with disposable storage to transfer a 2,101,324-byte padded GLB, reopen with edit authority, save a second revision and open the first revision read-only. The existing small GLB recovery test also passed. Live endpoints rejected an unknown project ID for upload, download and save. No multipart data was written to live Blob storage.

## Local history and module storage

[4a74251](https://schema-temple-builder-5m5bxncdr-domjanciks-projects.vercel.app) keeps content-addressed Builder files out of repeated editor snapshots. In Chrome, `test-glb-history.cjs` reproduced a browser storage error on 3e88872 after importing a 528,460-byte Steps GLB and adding 12 columns. The new preview stored one model, 140,038 bytes of editor data and 929,590 characters total for the project. Reopen, undo and redo passed. Local browser storage is still quota-limited. Use a portable file for larger projects.

All 477 active Windows native tests passed (five ignored), including a legacy snapshot migration and saving while an import is undone. Chrome on NVIDIA passed project persistence and the preview's two-part transfer with disposable storage. A concurrent software-rendered Chrome run lost the device and a parallel browser run timed out. The isolated hardware rerun passed. The [earlier Linux timeout](https://github.com/domjancik/schema-rs/actions/runs/52634173987) was waiting for the positive X sample. The motion test now inspects every frame after startup. The value thresholds and layout check are unchanged.

## 0.4.1-preview+3f64ff71d910.d56121131926

[Public preview](https://schema-temple-builder-studio-preview.vercel.app/) · [Immutable Vercel build](https://schema-temple-builder-q92e4xrqd-domjanciks-projects.vercel.app/) (sign-in protected). The production version remains 30095a4983ef.

Shift+H or Alt+5 removes aiming cones while preserving illumination and shadows. The Stage filters material textures at distance and draws timber framing on original and new Temple doors. Frames follow the door through parenting and mirroring. Project files stay unchanged.

[Classic comparison and measurement method](atlas-check.md#classic-viewport-comparison). 478 native tests passed with the frame geometry checks, plus the separate native depth benchmark. The public alias passed offline re-export of the Windows transfer, including the fourth framed door, as well as both routing variants for 9, 21 and 57 spots in two camera views. On NVIDIA Lovelace in Chrome the 57-light unpatched initial/front intervals were 11.65/11.6 ms median and 12.9/12.6 ms p95, with 60.7/45.8 MiB JS heap. Patched measured 11.6/11.75 ms median and 13.5/12.6 ms p95, with 9.1/4.7 MiB JS heap. Heap excludes GPU allocations and fluctuates with garbage collection.

## 0.4.1-preview+f1009e9ad799.3d243e946589

[Immutable deployment](https://schema-temple-builder-e898hkek6-domjanciks-projects.vercel.app/) (protected). Added independent module finishes and Stagehand support. Public preview Chrome verified a change from Clay to Slate using the offline planner, undo and exported Clay metadata.

## 0.4.1-preview+3c2b8cd7e681.23ad67000128

[Public preview](https://schema-temple-builder-studio-preview.vercel.app/) · [Immutable deployment](https://schema-temple-builder-377qk4eqs-domjanciks-projects.vercel.app/) (protected). Production remains 30095a4983ef.

[Builder top lights and finishes](scene.md#finishes-and-top-placement) now share typed actions with Stagehand. 484 Studio tests passed, plus six engine scene tests, ten cloud planner tests with doubles and ten Chrome workspace tests. A nested, rotated and scaled column test checked placement, parenting, output isolation, undo and portable transfer. In Chrome on the public alias, a Clay box retained its finish after undoing Slate, and the exported spotlight had the box as parent with local offset [0, 1.2, 0] metres. No live AI or hardware output was used.

## 0.4.1-preview+c402d84a4736.5bc41a8333c6

[Public preview](https://schema-temple-builder-studio-preview.vercel.app/) · [Immutable deployment](https://schema-temple-builder-hmxwcwh3n-domjanciks-projects.vercel.app/) (protected). Production remains 30095a4983ef.

Repeated compatible geometry uses shared meshes in Stage and shadow rendering. The [motion benchmark](atlas-check.md#shared-meshes-and-moving-objects) measured 1,088 bytes of geometry uploads per drag update with 16 domes, down from 2,555,904. Initial storage, grouping rules and limitations are documented alongside that measurement.

486 Studio tests, the separate Vulkan atlas benchmark and ten Chrome workspace tests passed locally. The public preview verified a four-column ring with actual indexed instanced draws in both passes, undo, reversed row export, and two independent GLB placements with a single resource and offline reopen.

## 0.4.1-preview+cc5cff714d97.1952ee0f478f

Stage now offers Diagram, Solid, Lighting and Presentation per pane. Both transform strips retain icon-only controls. Verified on the public test alias in Chrome, including separate Diagram and lit monitor draws. Local checks passed for 490 native tests, 11 browser workspace tests and the 9/21/57-light native shadow comparison. Preview deployment https://schema-temple-builder-eq9a5yzfi-domjanciks-projects.vercel.app. Production remains at 30095a4983ef.

## Desktop workspace preview baf5429

The native binary accepts `--workspace=temple` and `--workspace=build`. Verified both main windows on Windows x64 with the capture setting. The local optimized archive passed the extracted binary check with 883 triangles, three textures, 15 fixtures and output disabled. Its SHA-256 is `a39998ec95e44934e99826632f697e08ed4a76f8fc6ddc902f600a7264676524`. This digest is specific to the local ZIP. The packaging workflow logs a separate digest for each checkout and platform.

Linux x64 passed the [matrix run](https://github.com/domjancik/schema-rs/actions/runs/52645235469). Windows built and ran the engine but the runner lacked unzip. Use Windows System32 bsdtar for both creating and extracting ZIP files, as verified locally. macOS verification is still pending. No public desktop release or change to the browser alias.

## 0.4.1-preview+9c585201c528.3a5ecdd9144d

Projects now checks compatibility on demand and reuses its window. Desktop Share uses the portable archive. Portable chat inclusion expires after one export. Verified in Chrome on the [public test alias](https://schema-temple-builder-studio-preview.vercel.app/) by inspecting three archives with the same applied conversation. Only the explicitly included one contained the prompt and reply. Production remained at 30095a4983ef.

Local tests passed for 492 native cases and 14 Chrome workspace and project cases. The Windows x64 optimized ZIP passed extraction and the offline workspace check with 883 triangles, three textures and 15 fixtures. SHA-256 `dc53fca391e2be9c60a6c2fbc3c8d0bc07a821a1dc983c19be3dc382c2a1fb17`. The first Apple Silicon CI job was cancelled before execution due to hosted runner capacity. [Packaging follow-up](https://github.com/domjancik/schema-rs/actions/runs/52646824509) covers the earlier archiver change. No macOS verification claimed.

## 0.4.1-preview+7bcf2116ec59.97d65ac1f265

The [test alias](https://schema-temple-builder-studio-preview.vercel.app/) supports importing Classic links as independent copies. Production stays at 30095a4983ef. The hosted client passed test-classic-link.cjs in Chrome against a disposable store, including keeping an unsaved door in the source tab, loading an older version and creating a fresh share without the Classic invite, edit key or conversation. The live service rejected unexpected tokens and nonexistent IDs and versions. No live Classic customer record was used.

Local results were 492 native tests, 14 Chrome workspace checks and 10 project service tests. Earlier CI runs on SwiftShader exhausted 180 seconds on the mode and repeat checks. The suite now waits for two frames after input instead of four or five, with the same geometry, render pass and export assertions. The previous Windows and Linux archiver jobs passed. The hosted macOS runner was unavailable twice and a single-job retry was requested.

## 0.4.1-preview+0bebd37b5ea4.4e6c199a7c35

Projects presents conflicting Classic layouts for review. Compare changed parts in list order, then select either entire layout or cancel. The review is temporary and never enters the project. The migration report identifies the choice. Numeric differences below normal display precision expand when the rounded values would otherwise look identical.

494 native tests passed. Chrome checked file import, cancellation, both choices and reopening on the public preview. The shared-link test used disposable storage and verified the Scene choice in a fresh share. The optimized Windows archive passed extraction and the capture-only workspace check. Local ZIP SHA-256 `aaa42df16eab93b449dc26ac1432acdbfc627691ef64913f1a93fa6771eceacf`. Production remains at 30095a4983ef.

## 0.4.1-preview+dab0776b1c58.4ee6a7331046

Stagehand can now create a group and refine it with fixture parenting without Builder. See [Core hierarchy in Stagehand](stagehand.md#core-hierarchy-in-stagehand). The shared preview serves this revision. Production remains at 30095a4983ef.

Checks passed for 496 native tests (5 ignored), 12 hosted planner tests using provider doubles, and Chrome on the local build and public alias across four extension combinations. No live AI request was made. The local Windows ZIP passed extraction and a capture-only workspace check with 883 triangles, 3 textures and 15 fixtures. SHA-256 `b0abf56f30f0b68a0a8419279f66bf0ac3a5968ded5af3120119364e26911522`.

All three platform package jobs passed on the [earlier packaging workflow](https://github.com/domjancik/schema-rs/actions/runs/52646824509), including the macOS retry. These jobs cover the packaging scripts at that revision.

## 0.4.1-preview+d66891808c77.91565e7b61a5

[Folder revision checks](hosting.md#local-revisions-and-recovery) now detect attachment-only changes. Save copy preserves the open revision independently of newer files on disk. Desktop Studio serializes writers to the same project folder. Chrome reproduced the stale save on the prior preview and confirmed the revised behavior on the shared alias. Production remains at 30095a4983ef.

See the [verification checklist](verification.md) for storage and native results. Two additional native WGPU tests passed on Vulkan, RTX 4070 Laptop GPU, driver 617.42. Repeated and baked caster depth matched at 9, 21 and 57 lights. The two measured camera angles gave GPU queue intervals of 1.11/1.09 ms, 2.29/2.52 ms and 3.96/2.40 ms respectively. These are isolated Stage measurements, excluding the rest of the Studio UI.

The Windows archive passed extraction and capture-only startup with 883 triangles, 3 textures and 15 fixtures. Local ZIP SHA-256 `68ea40e9f8023767f5ee9156305c6aeb2eb2718cea784869dd99d22180e3fa9a`.

## 0.4.1-preview+c67b21fead97.1ccb2284891e

The public preview uses [per-project browser locks](hosting.md#local-revisions-and-recovery). Two separate Chrome tabs opened one project and added different stacks. One saved and the other retained its draft for Save copy. The test verified both saved inventories, a refused download while another tab held the lock and a successful export after release. It passed locally and on the public preview in temporary profiles. Production remains at 30095a4983ef.

498 native tests passed with five ignored. All 18 local Chrome project, workspace and offline tests passed. The finish and parented-light check also passed separately under SwiftShader after replacing redundant frame waits with scene generation and fixture count checks. The earlier Linux CI timeouts predate that test change. This browser update does not replace the Windows archive from d668918.

## 0.4.1-preview+744e2292a453.88c23407a9c4

Share now saves library stacks and attached project files. The Share panel shows the attachment count and indicates when the saved version excludes a visible Stagehand draft. See [resource limits and version compatibility](hosting.md#large-project-resources). Production remains at 30095a4983ef.

499 native Studio tests passed, with five ignored. The combined local run passed all 16 workspace tests and 28 service tests. Two independent Chrome profiles exercised the public browser build against the matching API handler with disposable storage. With chat opted in, the viewer received the committed box before Apply, then the new column and applied message after Apply and Save. The file test verified an empty attachment, a binary file spanning two upload parts, one additional stack and no local editor history in the recipient's portable export. The public checks did not write to the live Blob store or call AI.

## 0.4.1-preview+54dae66c295d.cf4a5de14066

[Preview](https://schema-temple-builder-studio-preview.vercel.app/?workspace=temple) · [Deployment](https://schema-temple-builder-n09zb3kvk-domjanciks-projects.vercel.app) · source `54dae66`. Production stays on `30095a4`.

Live fixture references resolve inherited motion in fixture order. Explicit setup coordinates stay fixed. A two-metre offset under a parent translated three metres and rotated a quarter turn now gives a distance of √13 metres from the origin. A test-only follow-up assigns the virtual emitter its neutral address.

Verified 108 engine tests, 500 Studio tests (5 ignored), 50 browser and service tests and the extracted Windows archive with output disabled. A 120-frame Stage and headless comparison covers a nested lamp, an emitter, a distance stack and changing receiver RGB. The Temple exports matched for 120 frames at 40 Hz with 80 output changes. Chrome on the public alias confirmed icon-only tools, direct box drag, undo, Alt+wheel and W/E/R handle drags.

## 0.4.1-preview+83c8f5fe6984.fbac122e53ae

[Public preview](https://schema-temple-builder-studio-preview.vercel.app/?workspace=temple) · [Deployment](https://schema-temple-builder-gv0qjjein-domjanciks-projects.vercel.app) · source `83c8f5f`. Production remains on `30095a4`.

Builder can recover missing or damaged imported geometry. Use **+ GLB** with the original model. The content address identifies all its placements even when the filename changed. Undo returns the original resource state. Archive integrity checks still run before opening.

Chrome on the public alias restored both placements offline from one renamed model (384 triangles). The local suite passed 501 Studio tests with five ignored and 50 browser and service checks. Verified the extracted Windows archive with 15 fixtures and output disabled. A follow-up test for independent AI and edit access passed with the other 13 project service tests using local storage and a stub planner.

## 0.4.1-preview+f11a2525fa4e.aa2e5b17a0f7

[Public preview](https://schema-temple-builder-studio-preview.vercel.app/?workspace=temple) · [Deployment](https://schema-temple-builder-m11m3ncfd-domjanciks-projects.vercel.app) · source `f11a252`. Production remains on `30095a4`.

Stagehand now follows keyboard focus when Original changes to Preview. Tab exits the composer on the first press. Short draft panes use an inline message field and Send button so comparison and confirmation remain accessible.

The previous build left focus on a removed button and the next Tab jumped to Builder. On this preview Chrome completed comparison and cancellation without an edit, then applied a second draft once. The mobile test passed at 390 × 844 and 844 × 390 in Chromium touch emulation. Native Studio passed 502 tests with five ignored, the browser and service suite passed 52 checks, and the extracted Windows archive opened the Temple workspace with output disabled.

## 0.4.1-preview+7f0a1f55fc10.4e9d956f76b4

[Public preview](https://schema-temple-builder-studio-preview.vercel.app/?workspace=temple) · [Deployment](https://schema-temple-builder-k4q89gfup-domjanciks-projects.vercel.app) · source `7f0a1f5`. Production remains on `30095a4`.

Stage checks placement bounds before redrawing shadows for a moving module. The 57-light edge test updated 17 tiles and matched the full depth map. See [measurements and limitations](atlas-check.md#selective-caster-updates-on-7f0a1f5). Verified 503 native tests, two additional WGPU checks, 52 service and browser tests, the Windows archive and hardware Chrome on the shared alias. Forced Windows SwiftShader lost its device.

## 0.4.1-preview+0fb8567c1c5a.63b3fabb042f

[Public preview](https://schema-temple-builder-studio-preview.vercel.app/?workspace=temple) · [Deployment](https://schema-temple-builder-2aeldj5cd-domjanciks-projects.vercel.app) · source `0fb8567`. Production remains on `30095a4`.

[Studio provider activation](../../crates/studio-extensions/README.md) is a separate Rust package. Dispatch and panel lookup exclude rejected declarations. Project remounts recheck dependencies against session choices. Third-party binary loading remains deferred.

Verified three package tests, 505 Studio tests with five ignored, 52 browser and service checks and the extracted Windows build. The public preview passed four browser activation profiles. No cloud API calls were needed to edit lighting, create a group or restore geometry after toggling Builder.

## 0.4.1-preview+0482a2f1b86f.dde925de7868

[Studio preview](https://schema-temple-builder-studio-preview.vercel.app/) moved to [this deployment](https://schema-temple-builder-arsxi9bk9-domjanciks-projects.vercel.app) at `0482a2f`. Production remained at `30095a4`. [Stagehand workflow discovery](stagehand.md#discovering-studio-workflows) adds scoped command help, per-block editable properties, driver identities and typed color insertion in an additive mix.

Windows passed 506 Studio library tests with five ignored. The Windows x64 ZIP passed archive and extracted workspace checks with 883 triangles, three textures, 15 fixtures and output disabled. The combined local Chrome and host suite passed 55 tests. A separate run on the public alias exercised the WASM client and intercepted the Stagehand endpoint to run the matching host planner with a simulated provider. This did not test paid AI or grant preview access to production credentials.

## 0.4.1-preview+0e80f77bcfcc.68f3521d7e31

[Shared preview](https://schema-temple-builder-studio-preview.vercel.app/) moved to [this deployment](https://schema-temple-builder-cz75u3qx6-domjanciks-projects.vercel.app). Production stayed on `30095a4`. The previous planner check bypassed the invite handler, which discarded command labels. The host now forwards them. The red regression test passed after the fix, along with the other 31 cloud tests. The alias passed the corrected Chrome check using the real WASM request and a local copy of the access handler and planner with simulated storage and model responses. No production credential was used.

The [desktop transfer check](verification.md#desktop-transfer-check) passed in the extracted Windows x64 archive at `fa852ba`, SHA-256 `9b2fda2de486ee368a87f7224b3dc000d9cd90d0138fcff761e90818ab220e17`. The [package run](https://github.com/domjancik/schema-rs/actions/runs/52667430768) tracks verification on the hosted runners.

## 0.4.1-preview+e1bb8706240d.da135c459a4e

The [public preview](https://schema-temple-builder-studio-preview.vercel.app/) moved to [this deployment](https://schema-temple-builder-gl33tfrx4-domjanciks-projects.vercel.app). Production remained at `30095a4`. [One-time review](stagehand.md#one-time-review) asks for missing categories before preview, keeps Apply separate and preserves the user's permission toggles. On the alias, adding a spotlight required approval, changed history only on Apply, undid cleanly and requested access again. The local keyboard test verified initial focus on Cancel. Hosted AI responses remained simulated.

The Windows x64 ZIP at `102423b` differs from the deployed source only in a Rust test. SHA-256 `565b639f7c1b18938d19f12fab11dfd6704bb43e1fed3378554c68e889687773`. The extracted binary passed workspace and Windows transfer checks. Windows passed 508 active Studio library tests with five ignored. The combined host and browser suite passed 57 tests.

The [earlier distribution matrix](https://github.com/domjancik/schema-rs/actions/runs/52667430768) at `fa852ba` passed extracted archive, workspace, Windows transfer and headless checks on Windows x64, macOS arm64 and Linux x64. [Mesa depth parity and public hardware measurements](atlas-check.md#mesa-depth-comparison-and-public-preview-recheck) cover the earlier Linux run and the current browser preview separately.

## 0.4.1-preview+4ee552de39a3.8c0aaa4794c4

The [public preview](https://schema-temple-builder-studio-preview.vercel.app/) moved to [this deployment](https://schema-temple-builder-ghdawca8t-domjanciks-projects.vercel.app). Production remained at `30095a4`. [Applied edit history](stagehand.md#reviewing-an-applied-edit) links a response to the change list and keeps a local follow-up pointed at the most recently edited effect when identifiable.

Windows passed 510 active Studio library tests including the pinned transfer, with five ignored. The combined browser and hosting suite passed 58 tests. Chrome on the alias applied a pulse and a growing sphere, slowed the sphere without creating another fixture, expanded the applied changes and verified undo and redo. Local Chrome also decoded three exports to check that the transaction ID and conversation were present only on opt-in. Hosted model responses were simulated.

The extracted Windows x64 ZIP for `4ee552d` passed the workspace and transfer checks, with hardware output disabled. SHA-256 `24017b12e2b0abb4f2f74faa7de0940cb60faab73881dc3302be382335ddc61c`.

## 0.4.1-preview+064ab029c0a3.5f2690f098b1

The [Studio preview](https://schema-temple-builder-studio-preview.vercel.app/) moved to [064ab02](https://schema-temple-builder-e6e7vkv1m-domjanciks-projects.vercel.app/). Production stayed on 30095a4. Browser sharing checks for newer chat history and replaced edit links. See [sharing behavior](hosting.md#rechecking-a-shared-link).

All 60 local browser and service tests passed. The expanded invite regression also passed separately with a simulated issuer. Chrome on the preview switched Stage modes, paused before copying a link after another editor added chat, preserved the original save base through a 409 and stopped copying revoked edit links. Project storage and the clipboard were intercepted for this check. No live invites or outputs.

The transform controls retain icon-only buttons and W/E/R hints. On the preceding preview with the same Rust UI, Chrome verified Alt+wheel without camera motion, direct movement while Stretch was active, undo and one command per axis drag for each of the three tools.

## 0.4.1-preview+a6405bf49bbc.a64e0ccdb4b7

[Studio preview](https://schema-temple-builder-studio-preview.vercel.app/) runs [a6405bf](https://schema-temple-builder-pb25tsfvl-domjanciks-projects.vercel.app/). The previous preview is 064ab02. Production remained at 30095a4. See [changes during upload](hosting.md#changes-during-an-upload).

All 61 service and browser checks passed locally against the packaged site. Chrome with a temporary in-memory project store also passed the delayed-save test on the public preview. A new box placed while Create was pending stayed local until the next Save. Undo and redo changed the save indicator in both directions. The Windows x64 archive was extracted and checked with hardware output disabled. It restored the Temple workspace (883 triangles, three textures, 15 fixtures) and the offline handoff with resources, parent and lamp edits, stacks, effect links and chat.

The candidate passed 511 active Rust tests. A further P5 regression test in `builder/tests.rs` brings the total to 512 passing and five ignored. It moves a spotlight using the X gizmo from each of two Stage panes, checks camera and fixture identity, and undoes both movements. No live AI or device access was used.

### Software rendering checks

[Linux run 52667439561](https://github.com/domjancik/schema-rs/actions/runs/52667439561) and [run 52668141483](https://github.com/domjancik/schema-rs/actions/runs/52668141483) timed out waiting for Stagehand Apply. The workflow test now waits for rendered frames and checks AI mode, prompt focus, submitted text, planner passes, Apply and Undo. It passed on Windows with the NVIDIA GPU and forced SwiftShader. The cause on Linux needs confirmation on the new revision.

Both new Share tests also wait for the rendered controls and asynchronous results. Both passed again on NVIDIA. Forced Windows SwiftShader reported device loss on both after the wait change. Keep the device-loss assertion enabled. See [prior software checks](atlas-check.md).

## 0.4.1-preview+1064eb3b9f4e.5022a975687c

[Studio preview](https://schema-temple-builder-studio-preview.vercel.app/) runs [1064eb3](https://schema-temple-builder-o46pbvjx8-domjanciks-projects.vercel.app/). Rollback target a6405bf. Production remained at 30095a4. Only the browser runtime changed. The desktop package remains a6405bf.

[WebGPU recovery](gpu.md#browser-graphics-recovery) keeps the editor open through one device replacement. On Windows, 512 Rust checks passed and five were ignored. The packaged site passed 63 Chrome and service checks on the NVIDIA GPU. In a fresh Chrome profile on the public alias the first device reset restored active rendering, camera and draft controls. The second showed portable recovery with chat off. The project reopened at 855 triangles after adding a column to the 845-triangle workspace. The archive preserved applied history on opt-in and excluded the pending proposal and test credential.

Forced Windows SwiftShader still failed the Share run. Chrome reported two device losses during the first test and the next page timed out during initialization. The recovery feature does not establish support for a repeatedly failing driver. No physical output, real invite, live model or shared project was used.

## 0.4.1-preview+e506827e18ba.9409aa04123e

[Studio preview](https://schema-temple-builder-studio-preview.vercel.app/) runs [e506827](https://schema-temple-builder-oa8hod2p4-domjanciks-projects.vercel.app/). Rollback target 1064eb3. Production stayed at 30095a4. This browser build includes [invite cleanup](stagehand.md#closing-an-invite) and [older hosted extensions](hosting.md#reading-older-hosted-extensions).

Windows passed 513 Rust tests with five ignored. All 65 packaged browser and service checks passed on NVIDIA. Tests reproduced the leftover invite form and missing portable data before their respective fixes. A revised multi-tab test waits for the deliberately held lock to finish and observes both real Web Lock promises to distinguish the new race from the earlier forced conflict.

On the public preview with intercepted in-memory storage, a shared version kept its outer records on in-place save and promoted them into the bundle on copy. Conflicting records were rejected. Overlapping physical channels triggered engine validation before the repatch dialog. The starting document retained no writer controls. This did not exercise cancelling a pending repatch. No real project, invite or hardware output was used.

## 0.4.1-preview+a97ead4c1011.ee17933bfd00

[Temple preview](https://schema-temple-builder-studio-preview.vercel.app/?workspace=temple) · [deployment](https://schema-temple-builder-7nabyw9gi-domjanciks-projects.vercel.app) · capture only. Production stayed at 30095a4983ef. No account settings, secrets or hosted projects changed.

The Builder and Stage toolbars keep icon-only Move, Rotate and Scale controls with hover hints and W/E/R shortcuts. Chrome on the public alias verified Alt-wheel cycling, direct box movement with undo, and one transaction per axis drag for Move, Rotate and Stretch on ea7d74b6c67f. All three preview packages use WASM 229abe0694b8. The final web shell waits for successful streaming compilation before installing an offline copy, bypasses HTTP cache writes for installation, and embeds the original HTML to avoid Vercel feedback injection. Chrome on a fresh profile opened the public preview online and then launched Builder, Temple and Stagehand-only bookmarks offline. Keep credentials, project queries and API calls out of fallback handling.

On loopback, Chrome upgraded from e506827e18ba to 632eaf69db10, saved an extra door, rolled back to the earlier editor, opened the 883-triangle scene, upgraded again and started offline. Byte comparisons covered all local project rows. Windows package 6b8c8d7 also exported a synthetic edited project for an independent no-kit receiver. Linux and Windows packaging succeeded in [the platform run](https://github.com/domjancik/schema-rs/actions/runs/52676889522). Check that run for macOS and the cross-runner handoff.

## 0.4.1-preview+cf579f044e4c.d8e90bb6bd4f

[Preview deployment](https://schema-temple-builder-cfy6nz05b-domjanciks-projects.vercel.app) moved the shared alias forward from a97ead4. The root engine and Studio use the same unpatched fixture rules. Chrome added a light parented to a door and applied a local Stagehand look on the alias. Headless comparison of both downloads matched all 16 fixture poses, one explicit preview light and the routed bytes for 120 frames at 40 Hz with 80 changes. Separate copies with a non-neutral address and a changed preview dimmer both failed as expected. Studio passed 513 active native tests and all 65 local browser and service tests. Capture only, production unchanged.

The [desktop transfer run](https://github.com/domjancik/schema-rs/actions/runs/52676889522) at 6b8c8d7 completed after retrying a macOS capacity cancellation. Extracted Windows x64, Apple Silicon and Linux x64 builds each exported a synthetic project. A clean Linux receiver with no embedded kit restored 883 triangles, three textures, the edited lamp and nine linked effects from each export. Refinement and undo passed on all three. That evidence predates shared output patch and map storage changes.

## 0.4.1-preview+1138cb47f2e9.6bdfa46ed309

[Preview deployment](https://schema-temple-builder-gflrwg1wd-domjanciks-projects.vercel.app) followed cf579f0. Floor plans and calibration now survive editable folders and portable archives. The public Chrome check verified that the lighting copy omitted the synthetic PNG. Local checks passed 513 active Studio tests, 65 browser and service tests, and 16 engine integration tests. The [Windows, macOS and Linux archive check](https://github.com/domjancik/schema-rs/actions/runs/52681727170) verified a clean receiver for each export, including map separation, restored geometry and one undo after refinement. Production remained on 30095a4.

## 0.4.1-preview+bf32861c9c12.427ac439f6b9

[Temple preview](https://schema-temple-builder-studio-preview.vercel.app/?workspace=temple) · [Vercel build](https://schema-temple-builder-ibnk2w9ca-domjanciks-projects.vercel.app) · WASM `feef9055d24a`. Restore the preview alias to [1138cb4](https://schema-temple-builder-gflrwg1wd-domjanciks-projects.vercel.app) for rollback. Production remains at `30095a4983ef`.

Studio links the workspace engine directly. The packaged site passed 65 Chrome tests including device recovery. On the public alias, Chrome exercised the icon toolbar, Alt+wheel, W/E/R, direct dragging, undo and constrained Move, Rotate and Stretch. Native Studio passed 513 tests with five ignored. Three scoped controller tests passed over loopback. No live output or hosted AI was used.

## 0.4.1-preview+fc2f675d8cf6.6a093434b7f9

[Temple preview](https://schema-temple-builder-studio-preview.vercel.app/?workspace=temple) · [Vercel build](https://schema-temple-builder-bzylpi5n9-domjanciks-projects.vercel.app) · WASM `327b5026f028`. The prior alias target is [bf32861](https://schema-temple-builder-ibnk2w9ca-domjanciks-projects.vercel.app). Keep production on `30095a4983ef`.

Stage now offers the installed editor for compatible geometry when the panel is closed. The wide desktop header places it beside Reference. No change to the project format, Temple kit, extension versions or output configuration. All 25 Chrome workspace journeys passed on the packaged build. Chrome on the public alias closed and reopened Builder with 845 triangles and zero history entries. Desktop workspace compilation passed after restricting Rhai's WebAssembly bindings to wasm32.

The [desktop transfer run](https://github.com/domjancik/schema-rs/actions/runs/52683960903) at `a9755d3` verified direct engine linking on Windows x64, Linux x64 and macOS arm64. A clean Linux build without embedded assets reopened each project with 883 triangles and three textures, excluded the map from playback and refined and undid the nine-lamp pulse. This run predates the header shortcut. For `bf32861`, both downloads matched across 120 frames with 80 output changes. A rollback to `1138cb4` preserved a new door and the updated Studio reopened offline.

## 0.4.1-preview+05810cfb9844.7770a3a6623c

[Immutable deployment](https://schema-temple-builder-hzwd8n1ji-domjanciks-projects.vercel.app) · WASM `12be4ba50f5b` · rollback target [fc2f675](https://schema-temple-builder-bzylpi5n9-domjanciks-projects.vercel.app). Production remains on `30095a4983ef`.

The first browser regression on `fc2f675` found the original hosted editor attached after a successful **Save copy**. With disposable storage on the fixed build, ordinary Save retained the link. Save copy cleared it. Sharing the local copy created independent credentials with chat excluded. The public preview also preserved the committed conversation, discarded a one-time proposal and reset the portable chat switch. Native Studio passed 516 tests with five ignored. All 26 Chrome workspace journeys passed on the packaged build. No production project, AI call or hardware output was involved.

## 0.4.1-preview+842d30e48c97.db6eb42672d3

[Immutable deployment](https://schema-temple-builder-ovh5xcvnk-domjanciks-projects.vercel.app) · WASM `1b97e6e350aa` · rollback target [05810cf](https://schema-temple-builder-hzwd8n1ji-domjanciks-projects.vercel.app). The assembly importer reads portable project branches with closed dependencies into the current document. See [steps and restrictions](scene.md#import-an-assembly-from-a-portable-file).

Native Studio passed 523 tests with five ignored. All 61 combined browser workspace and service tests passed. The public alias imported a door and child spotlight into another project. Chrome checked Cancel, one Apply, undo/redo, the exported parent link, matching stacks, no patch, no source conversation even on an opted-in export and offline reopen. The desktop driver added afterward exercises the import from each extracted archive.
