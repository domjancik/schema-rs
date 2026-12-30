# Studio release evidence

Use this index alongside the [release gates](../studio-integration-plan.md#12-release-gates). A passing unit test proves its assertions only. This is a review checklist for Preview. Stable sign-off is still open.

## Repeatable checks

### Finger selection and mobile editing

From `apps/studio` run `node --test --test-name-pattern=Touch release/workspace.test.cjs` against the packaged site. Repeat with `STUDIO_TEST_SWIFTSHADER=1` for the software path. The 390 × 844 phone check uses DPR 2 and actual Chromium touch events. It derives the expected light IDs from projected markers, checks that a box drag exits the tool without camera motion or history, and continues through placement, direct movement, a gizmo drag, pinch, split resize, landscape, Stagehand Apply and undo, Stack and a provider-free Stage. Wait for rendered frames after interactions. A fixed 550 ms delay can expire before the next hit map on software rendering.

The 7bad1bd6c1ec browser artifact left the box active and selected zero of seven expected lights. The 769d971daabb artifact passed the same gesture and the remaining mobile flow on NVIDIA Lovelace and SwiftShader. These are emulated contacts. Physical device checks remain open.

### Session recovery and matching desktop package

The capture preview at `28db0d2ed11d` passed 549 Windows Studio library tests (5 ignored) and 82 browser and hosted-handler checks. The additional Chrome check in `release/test-stalled-backup.cjs` passed separately on that same WASM artifact. Run it with `node --test --test-name-pattern=stalled release/workspace.test.cjs` in `apps/studio`. The test holds a project upload open, downloads the backup, verifies the Trigger, Hold and Attack/Decay chain on each of nine physical fixtures, then returns an unusable response. A separate browser context imports the backup offline and checks the content, extension files, resources, scene and chat choices. No hosted storage is involved.

The matching local Windows x64 ZIP has SHA-256 `7fbb6487e355d19676fbe7dc6cf3fbced66bb8d1188b4b54be2e33f96f345c4d`. The headless check reached tick 4213. Both launchers presented frames with the capture revision in their titles. The extracted binary passed the output guard, assembly check and the two-light browser round trip described below. This is same-machine evidence. The earlier [three-platform package run](https://github.com/domjancik/schema-rs/actions/runs/52706165568) and its Linux receiver passed on `99b8a82`.

Classic imports with overlapping channels are exercised by `classic_opening_view_follows_only_an_accepted_patch_review` and the Chrome workspace test “Classic channel review”. The source uses two lamps on channel 1. Cancel keeps the open scene. A resolved draft must pass engine validation before restoring the saved camera and selection. Native coverage includes leaving the conflicting lamp unpatched. Assembly inspection still requires a valid source without installing it.

Run from the repository root using Rust 1.96.0. The release workflow builds the browser artifact before running the Chrome tests. Run the browser commands from `apps/studio` with the dependencies described in its README.

```sh
cargo +1.96.0 test --locked -p atelier --lib -- --test-threads=4
cargo +1.96.0 test --locked -p schema-rs --test project_folder
cd apps/studio
node --test --test-concurrency=1 release/projects.test.cjs release/cloud/projects.test.cjs
node --test --test-concurrency=1 release/cloud/access.test.cjs release/cloud/stagehand.test.cjs release/workspace.test.cjs
```

For the storage preview at `d668918`, the first three test commands passed locally with 498 active Studio tests, 7 engine folder tests and 12 project tests. Five optional Studio tests were ignored. The independent public Chrome run used a fresh profile, modified an attachment on the local origin, refused the stale save and checked both file inventories. It reproduced the incorrect success on the prior preview. Cloud tests use disposable storage.

### Browser sign-out

Build Studio WASM in `apps/studio/web` and make Chrome and playwright-core available. Leave `STUDIO_TEST_SITE` and `STUDIO_TEST_DESKTOP` unset. Run `cargo test --locked -p atelier --lib node::sharing::tests::browser_against_desktop -- --ignored --exact --nocapture`. The test supplies a disposable loopback URL in `STUDIO_TEST_DESKTOP`. The paired browser must send an empty authenticated POST and receive HTTP 204 before reporting successful sign-out.

### Desktop transfer check

The integrated package job sets `SCHEMA_CAPTURE_REVISION` to the Git commit during compilation. This pilot refuses the native sender at review and at the port. `--check-workspace` confirms both quick start and normal review refuse local output. `--version` must match the build record even without runtime environment variables. The ordinary Studio build retains its original output review flow.

On Windows the [99b8a82 package source](https://github.com/domjancik/schema-rs/tree/99b8a82/apps/studio/release) passed the local versioned build and extraction check. The headless process reached tick 4191. Both Open Temple and Open Builder presented frames in separate capture sessions and showed the correct revision. The browser at b099e5b exported a paired door to the extracted binary and verified both lights on offline return. The local ZIP digest was `aee63e56ec675562c5794aed648fb6259ec5c3f8487e13a221229a1e8fb5119a`. Rebuilds can have different digests. The [CI package run](https://github.com/domjancik/schema-rs/actions/runs/52706165568) checks all three targets separately. No release is published.

From `apps/studio`, run `node release/test-transfer.cjs windows.schema.json` with a fresh output path. This reconstructs the digest-checked synthetic Windows export used in browser tests. Set `STUDIO_TEST_WINDOWS_COPY` to its absolute path when running the extracted binary with `--check-workspace`. The check opens the transferred project, adds an amber pulse, disables all optional editors and changes a parent door and its lamp. It then opens the new portable copy with the editors restored. By default the project stays in memory. Set `STUDIO_TEST_HANDOFF_FILE` to a new path to export the synthetic result. On a second machine run the capture-only binary with `STUDIO_TEST_HANDOFF_INPUT` pointing to that file and `--check-workspace`. The receiver can run from an empty directory without a bundled Temple kit. It verifies scene resources and parenting, refines the transferred pulse on nine lamps and undoes the edit. No user project folder or output device is required.

The package matrix runs this check on Windows x64, Apple Silicon and Linux x64. The fixed incoming file carries the original geometry, stacks, child transform and opted-in conversation. The sender adds a map, a managed pulse and a synthetic `vendor.labels` version 7 record with bilingual labels anchored to the door and a binary palette. Neither side has a labels editor. The sender compares the version inventory and all attachment bytes after moving the door and lamp with optional editors disabled.

The clean receiver checks the labels against the restored parent ID and the palette against the original seven bytes. It exports a copy without chat and compares its scene against the incoming scene with only the Stagehand conversation removed. Lighting, geometry resources, effects and other attachments must survive. It then refines the pulse and verifies undo with chat included. Regenerate the synthetic handoff with the matching sender before running the receiver. The separate Rust hierarchy test covers Save As and reload on disk.

### Browser to desktop and back

From `apps/studio` run `node release/browser-transfer.cjs browser.schema.json` with a fresh destination. This restores the exact Chrome download made by the paired-light test on 3a33c16. Its SHA-256 covers the complete archive including the Temple mesh. The compressed fixture contains a marker for that asset. Only synthetic test data belongs here.

Set `STUDIO_TEST_BROWSER_INPUT` to the absolute path of that file and run the extracted Studio executable with `--check-workspace`. To keep the result set `STUDIO_TEST_BROWSER_RETURN` to an unused output path. The package matrix performs this offline check on each platform. A two-metre X move of the parent door must move both child fixtures and their two managed aim positions. Other fixture data and stack values must stay identical. The check exercises one undo and redo, then saves and reopens with the same resources, geometry and unpatched fixtures.

To test the current browser writer, set `STUDIO_TEST_DESKTOP_BIN` to the absolute executable path and `STUDIO_TEST_SITE` to the packaged site. Run `node --test --test-name-pattern=separated release/workspace.test.cjs` with Chrome and playwright-core available. The test passes a new download to the native process in a temporary directory. It opens a fresh Studio document, disconnects the browser from the network and imports the native result. Check the log for the offline return message. Without `STUDIO_TEST_DESKTOP_BIN` this test covers browser placement and export only. The Linux verification job sets both variables.

To refresh the frozen export, set `STUDIO_TEST_BROWSER_FILE` to an unused file for the same browser test. Inspect the synthetic project and confirm chat and output are excluded. Update the expected digest and use `node release/browser-transfer.cjs --pack path/to/download` in a checkout with no existing `browser-transfer.gz`. Review the source revision and fixture together.

## Where to inspect each requirement

Paths in the table are relative to [Studio](../../apps/studio/) unless linked elsewhere. Recheck the indicated boundaries before release.

| Gate | Evidence to inspect | Additional check |
|---|---|---|
| G1 | [Registry tests](../../crates/studio-extensions/tests/registry.rs) verify platforms, collisions and transitive dependencies. `src/extensions.rs` covers test-provider registration, core command isolation and project remounts. `release/test-extensions.cjs` exercises four browser profiles with API calls monitored | Run the browser matrix after host or permission changes |
| G2 | `src/stagehand/precision_tests.rs` builds two groups with 18 fixtures and compares full authored projects, including undo and reopen | Preserve existing driver structure when extending edits |
| G3 | `src/stagehand/lifecycle_tests.rs` checks four selected lamps, revocation, stale revisions and late replies | Repeat with hosted access before releasing AI |
| G4 | `src/stagehand/spatial.rs` exercises five muted helpers, a retained source, receiver retargeting and atomic refusals | Recheck custom receiver and driver handling on new effects |
| G5 | `src/stagehand/lifecycle_tests.rs` and `src/stagehand/tests.rs` compare Original and Preview through refinement, cancellation and one apply. `release/test-preview-isolation.cjs` checks the saved project and opted-in chat from another browser profile before and after Apply | Keep the viewer test disarmed and independent of writer storage |
| G6a | `src/hierarchy/tests.rs` compares Stage and headless playback through 120 frames of nested rotation and translation without providers. [Scene tests](../../src/scene/tests.rs) cover invalid transforms. [Fixture references](../../tests/fixture_references.rs) check evaluation order and setup positions | Keep the animated reference test when changing capture or parenting |
| G6b | `src/extensions/objects/tests.rs` exercises copy and mirror with remapped provider links, deletion and undo | Check the unpatched copies before any output authorization |
| G7 | `src/hierarchy/tests.rs` round-trips a Temple project through core. `release/test-transfer.cjs` exercises offline transfer. `release/test-share-files.cjs` compares both binary and empty attachments and checks that saved library stacks reach the recipient | Repeat with the release archives on separate physical machines |
| G8 | `src/extensions/compatibility.rs`, `src/extensions/references.rs`, `src/storage/projects/portable.rs` and Classic import tests cover newer data, opaque links, known-kit repair and migration refusal. `src/builder/tests.rs` and `release/test-import-glb.cjs` exercise damaged third-party geometry, exact offline repair and undo | Archive integrity failures still require an intact copy |
| G9 | [Engine folder tests](../../tests/project_folder.rs), `src/storage/projects.rs`, `release/test-tab-save.cjs`, `release/test-folder-conflict.cjs` and `release/cloud/projects.test.cjs` | See [local locking and recovery limits](hosting.md#local-revisions-and-recovery) |
| G10 | [Atlas measurements](atlas-check.md), [matched Temple views](render-comparison.md) and [GPU notes](gpu.md) | Compare hardware and software rendering on the candidate before Stable |
| G11 | `release/test-playback.cjs` and [headless comparison](../../examples/compare_playback.rs) check evaluated poses, emitters and routed capture. [Playback export tests](../../src/bundle/playback.rs) reject a missing plugin by name and retain required component files | Repeat the comparison when the playback format changes |
| G12 | `release/test-opaque.cjs` and cloud access and project tests cover chat copies, capabilities and history. `release/cloud/projects.test.cjs` issues and revokes an unlimited invite through the administrator handler against the private test store, verifies denial before planning, saves with the original editor credential and inspects both recipient revisions | `release/test-invite-admin.cjs` checks that revocation does not transmit project credentials. Hosted verification still needs an authorized test environment. No real invite or provider was used |
| G13 | `src/stagehand/precision_tests.rs` compares the paired API, Inspector and Stagehand. `release/test-review-keys.cjs` follows keyboard focus from the composer through comparison, cancel and apply. `src/stagehand/tests.rs` checks six pane sizes. `release/test-mobile-stage.cjs` exercises touch | See [finger selection](#finger-selection-and-mobile-editing). Recheck on physical devices before Stable |

The Stagehand command and driver discovery checks use `src/stagehand/driver_tests.rs`, `release/cloud/stagehand.test.cjs` and `release/test-studio-workflow.cjs`. See [workflow inspection](stagehand.md#discovering-studio-workflows) for the request shape and provider boundary.

Review [versioned checks](releases.md) for platform and revision details. Package success from another commit cannot certify this candidate. No live AI call or physical output is required for the local commands above.

### Conversation exports and pasted links

The native test `desktop_review_exports_only_the_visible_selection` renders a narrow Share panel, saves selected text to a temporary folder, checks chronological order and pending proposal exclusion, and checks that a changed transcript or disabled provider cancels the old selection. The browser and desktop use the same completed exchange filter.

For G12, run the stalled upload check above. It applies an offline animation, switches to AI for a simulated follow-up and supplies synthetic credentials in both directions. The request must mask the pasted link while preserving the independent authentication field. Check the hosted document, unpacked backup and offline reopen. The Rust test `outgoing_chat_masks_access_links_without_mutating_the_editor` also verifies that the prompt and reply in local memory stay intact. No live model or user records are needed.

## Firefox Stage and keyboard checks

On the Windows RTX 4070 Laptop test host, Firefox 144.0.2 ran the public `112ee57` artifact at 9.20 and 9.30 Studio updates per second at 40% Stage resolution. The earlier `6bc1eba` artifact measured 9.28 and 9.29. Both used one outstanding frame. A separate instrumented run of `112ee57` measured 86 ms median queue completion despite 83 browser animation callbacks per second. The earlier `b90c82e` build allowed two frames and measured 17 ms median completion on the same machine.

The local `4b0e635` candidate starts at one frame, permits a second after three inexpensive draws and drops back on expensive draws, prolonged stalls or consecutive late frames. During the two ten-second samples it reached 56.25 and 60.41 updates per second at full Stage resolution. Peak pending completions were two and medians were 17 and 16 ms. These are local measurements. Set `STUDIO_TEST_MIN_UPDATES=40` to repeat the local threshold on comparable hardware. The default test reports update rates and checks the queue bound independently of machine speed. The Chrome frame queue test deliberately holds the first two completion callbacks. The native pacing tests cover recovery and repeated overload.

Run `node release/test-firefox-stage.cjs candidate/site previous/site` from `apps/studio` with a matching Playwright Firefox and WebGPU. Each package receives a fresh browser and profile. The test opens the full Temple workspace at 1550 × 960 on loopback, samples Studio frames for ten seconds, then runs the keyboard proposal and permission journey in a new document. It samples ten more seconds after adding a spotlight and checks that capture evaluation continues. The frame counts measure Studio updates, not display refreshes.

On Windows with Playwright Firefox 144.0.2, `bf678d4f27d2` produced 60.32 updates/s at 15 fixtures and 61.26 with 16. The prior `6e83675cbb14` produced 59.83 and 64.57 in the same run. Both passed the keyboard assertions. An earlier candidate sample measured 45.37 and 65.16 while a previous test browser was still open during startup. Reusing one Firefox process across both packages stalled during the second launch. These samples do not establish parity on other machines or sustained performance with large builds.

## Browser release rollback

From `apps/studio`, run `node release/test-rollback.cjs previous/site candidate/site` with two packaged site directories and distinct workers. The isolated Chrome profile uses only loopback. It installs the previous version, upgrades to the candidate with a simulated host toolbar, adds a door, applies the local blue lighting recipe and saves. It opens that project in the prior build, reinstalls the candidate, then opens the saved project offline. The test compares exported scene nodes, lighting stacks and explicitly included Stagehand messages at all three points. Each switch waits for the old tab to close and verifies cache replacement. The local project rows must match byte for byte and the offline document must exclude injected host scripts.

Passed with `6e83675cbb14` and `bf678d4f27d2`. The offline navigation uses `?workspace=temple`. The test enables diagnostic hit targets after the service worker serves the ordinary URL. Diagnostic URLs themselves remain outside the cache.

## Shared engine

The root `schema-rs` package provides the engine for Studio, the CLI and schema-web. No build script rewrites the evaluator. Run these checks from the workspace root with the pinned toolchain.

~~~sh
cargo tree --locked -p atelier --depth 1 -e features
cargo tree --locked -p atelier --target wasm32-unknown-unknown --depth 1 -e features
cargo test --locked -p schema-rs --no-default-features --lib --test studio_authoring --test unpatched --test map_images
cargo test --locked -p schema-rs --test instrument_continuous -- --ignored --test-threads=1
cargo test --locked -p atelier --lib
~~~

The isolated desktop target enables only remote control and output drivers on the engine. The browser enables browser support alone. Use the isolated package trees for this assertion because Cargo combines requested features when building multiple workspace members together.

The authoring session owns history. A playback projection checks its own current engine revision, applies one validated change and creates no independent undo entry. Live overrides follow active fade branches and leave saved values untouched. The controller tests explicitly use loopback with output disabled. An arming decision remains separate from enabling driver support at compile time.

### Native workspace and browser target

Run `cargo +1.96.0 check --workspace --locked` on the desktop host. Check `cargo tree --locked --workspace -e features -i rhai` and `cargo tree --locked -p atelier -p schema-web --target wasm32-unknown-unknown -e features -i rhai`. Only the second tree should contain Rhai's wasm-bindgen feature. The legacy web crate joins native workspace checks and Cargo unifies features across the selected packages. The target filter belongs on the dependency in the root manifest.

For the Stage editor offer, run the `stage_offers_a_compatible_editor` native test and `node --test --test-name-pattern=providers release/workspace.test.cjs` from Studio. The browser test closes Builder after remounting it, opens it again from Stage and compares geometry and history. The native test also covers a project without matching objects and a disabled editor.

### Project boundaries

- For G9, `recovery_forks_on_plain_save_and_keeps_both_revisions` covers unsaved work confirmation and independent recovery. `recovery_survives_damaged_current_manifest_or_editor` covers a corrupt project file and a broken editor record. The Chrome test `release/test-local-recovery.cjs` truncates a disposable browser save and reloads Studio, then checks that ordinary Save after recovery preserves both original storage entries byte for byte.

- `release/test-recovery.cjs` with `{localCopy:true}` checks Save, Save copy, a new link and independent chat defaults with the real handler and a disposable store. The native tests `cloud::local_copy_forgets_write_authority_only_after_success` and `stagehand::lifecycle_tests::fork_cancels_approved_drafts_and_late_replies_but_keeps_applied_chat` cover failed copies and responses arriving after a fork.
- [Assembly import](scene.md#import-an-assembly-from-a-portable-file) exercises G6b, G7, G8 and G12 together. Run `node --test --test-name-pattern=Assembly release/workspace.test.cjs` against the packaged site. It creates separate source and target projects, cancels the first review, imports the second, undoes and redoes one transaction, exports with chat enabled and reopens offline. The archive is checked for source prompt bytes, the patch, a parent link and identical stacks. The native tests in `src/hierarchy/branches/import_tests.rs`, `src/builder/assembly.rs`, `src/extensions/objects.rs` and `src/references/branch.rs` cover conflicts, damaged assets and stale review. `--check-workspace` also checks one detached import in the extracted desktop binary.
## Offline restart and handoff

From `apps/studio`, point `STUDIO_TEST_SITE` at the packaged site and run `node release/test-storage-restart.cjs`. The test fills a disposable Chrome profile, saves a door and nine Trigger → Hold → AttackDecay stacks, then reopens the compressed project offline in a new process. It checks chat inclusion, undo, redo and editing a chat-free export in another profile.

Run `node release/receive-handoffs.cjs <artifact-directory> <receiver-binary>` to test all three desktop senders in independent working directories. A missing platform fails the aggregate check while allowing the remaining checks to run.

### Desktop to offline browser and back

The Studio workflow runs the clean receiver on Linux, Apple Silicon and Windows after the package matrix. Each receiver downloads only the three synthetic handoffs and builds its own executable. Inspect the three platform lines in each receiver job. A missing archive fails the job after checking the remaining senders. A successful sender build alone cannot establish receiver compatibility.

From apps/studio, use the three synthetic handoff artifacts from a trusted Studio package workflow, a matching packaged Temple site and a capture-only Studio receiver built with `--no-default-features`. The ordinary desktop distribution deliberately fails the clean receiver check because it contains the kit. Install playwright-core and Chrome for the browser step. Choose new output directories on every run.

```sh
gh run download "$RUN" --pattern 'handoff-*' --dir "$INPUT"
node release/receive-handoffs.cjs "$INPUT" "$RECEIVER"
node release/browser-handoffs.cjs "$SITE" "$INPUT" "$RETURNED"
node release/receive-handoffs.cjs "$RETURNED" "$RECEIVER"
```

Use synthetic data only. The browser opts into exporting chat once per project. Each sender gets a fresh context on loopback with service workers blocked. The browser goes offline before import, checks the moved lamp and active lighting, then compares all file keys and the bytes they reference on export. The receiver verifies content independently, refines all nine managed lights in one edit and checks undo.

On Windows, [run 52824272529](https://github.com/domjancik/schema-rs/actions/runs/52824272529) supplied Windows x64, macOS arm64 and Linux x64 projects from 22c6e11. All three passed directly and after a Chrome round trip through Preview 22c6e11d3f5c.1083c1e0269b. Each retained 27 files including the binary palette, map, kit and chat. The workflow's separate software browser consent fix was backported to [PR 29](https://github.com/domjancik/schema-rs/pull/29). This local browser round trip covers a clean Windows recipient.

### Stagehand access during a spatial edit

Run `node --test --test-name-pattern=Stagehand.aims.four release/workspace.test.cjs` from apps/studio with STUDIO_TEST_SITE set to the built site. Repeat with STUDIO_TEST_SWIFTSHADER=1. The browser opens an invite fragment issued by the administrator handler against an isolated in-memory store. The access handler admits three requests to a deterministic planner without passing it the invite. After applying one refined edit and revoking the invite with a draft left, the fourth request must receive HTTP 403. The existing edit must still undo. Only that journey allows one console 403 from the Stagehand endpoint. This exercises the production handlers locally without spending a hosted draft.
