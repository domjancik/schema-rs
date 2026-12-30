# Stagehand interaction roadmap

[Stagehand handoff](stagehand.md) · [Studio integration](README.md) · [Sharing](hosting.md) · [Verification](verification.md)

## Local integration audit at c2de180

The interaction branch includes the clean-room base and Temple progress through b9545a0. Studio owns the loader, world transforms and typed parameter navigation. Stagehand uses those interfaces and owns the composer, chat components, planner integration and inspection requests. The later Classic bookmark branch remains independent. No release. Revert c2de180 to remove this audit's header, repair-context and measurement changes. No project schema change.

- P0 keeps Copy transcript visible at 242 px after scrolling. Manual copy after clipboard denial passed in Chrome. Correction requests carry the revision, draft counts and a sanitized validation issue with a zero-based action index and a known target when available. Cancellation, changed selection and revoked access discard late replies. Spatial tests cover four face hits with rotated parents and a raised guide. The existing fallback floor for negative fixtures without scene nodes remains outside this check.
- P1 reopens a generated Surface in a portable project after manual and planner refinement, with live bindings and no session pins. Browser coverage includes one Undo for 65 operations. Large-rig coverage uses scripted planner checks and separate Rust transaction tests.
- P2 and P3 compare offline samples with independent 32 Hz engine publications. The mask starts at its authored value, then consumes the previous tick of a periodic driver. Tests cover quarter periods, wrap and the following tick, plus a moving receiver crossing a spatial volume. Chrome exercised planner-selected 60 s and 40 ms windows in one request sequence. Each follow-up may use another credit. [Provider setup and sampling limits](../../apps/studio/STAGEHAND.md).
- Rust 1.96 Studio library passed 623 tests with six ignored on two threads. Formatting and 79 cloud tests passed. Chrome passed eight instrument and ten workspace journeys with software rendering, including offline restore, keyboard, touch, report consent, private drafts and clipboard denial. Model replies were simulated. No live quality, device output, Windows native clipboard or production claims. Strict Clippy remains outstanding as described below.

### Offline planner comparison

Run `node apps/studio/release/cloud/stagehand.metrics.cjs` at repository root. The optional trusted host callback `onMetrics` receives counts and timing. No automatic telemetry. Unknown token usage stays null. The comparison uses scripted answers and the same planner with legacy or enhanced capabilities. Bytes sum outgoing provider request bodies across the task.

| Scenario | Legacy bytes | Enhanced bytes | Enhanced outcome |
| --- | ---: | ---: | --- |
| Small edit | 12,495 | 14,088 | One target |
| Deep driver | 44,799 | 28,438 | One target |
| Duplicate ID | 25,451 | 28,571 | One target |
| Unsupported command | 12,504 | 28,299 | Explanation without mutation |
| Large rig | 22,739 | 190,429 | 300 of 300 targets over six calls including one correction |

The legacy large proposal failed, so the byte totals represent different outcomes. Network latency, real token costs and undo integrity cannot be inferred from this comparison.

## Earlier control and render checkpoint

Local revision 600b815 includes typed controls, automatic parameter exposure, temporary pins, session recipe recall, paged planner discovery, trace navigation and a timed isolation renderer. [Commands and limits](../../apps/studio/STAGEHAND.md#working-in-chat). No deployment. Revert 600b815 to restore the earlier control and sampling behavior. Current fetched main and Temple Builder progress tips were ancestors at verification.

- P1 supports numeric input, bool, enum and RGB using the current descriptor. Expose and Generate changes are previewed. Command search and inspection reference permitted operations only. Studio still validates and commits.
- P2 uses the exact time sample for the fixture and layer renders. The UI offers four views and three raster widths. Current Stage geometry, depth, a ground grid and approximate beams are supported. Shadow maps, calibration, live input and animated mesh transforms are excluded. Original and draft comparisons remain schematic.
- P3 includes trace links to evaluated driver nodes and session-only named control recipes. Recall rechecks permission, references, node IDs, types, options and bounds against a disposable engine copy. The active stack contributes up to 32 pinned values per recipe.
- Studio library passed 616 tests with six ignored. All 79 Node tests passed. Eight Chrome journeys passed with software rendering, including trace-to-driver navigation, changed enum selection and a pixel comparison between a masked blue layer and the fixture output. Local model responses were simulated. Studio formatting passed. Strict all-target Studio Clippy still reports 104 errors on the test target including previously existing warnings. No physical output or production checks.

## Reporting checkpoint

Local revision e53db86 on top of 644c0cb. Activation and rollback are local only. No deployment. [Setup, examples and staff retrieval](../../apps/studio/STAGEHAND.md).

- P0.1 now shows the outgoing browser conversation before saving, the local eligible count and known truncation. A separate editor-approved report can be downloaded in JSON or Markdown by staff using a dedicated secret and opaque ID. Expiry is enforced at seven days. Physical deletion is explicit or lazy after expiry. Do not enable collection without a configured secret. Revert the report endpoint, UI and packaging together. Keep deletion available for any previously collected reports.
- P1 includes a single capability-gated correction of a failed continuation within the same eight responses and deadline. The original action prefix stays intact. The 300-fixture test covers two refinements and one undo. The 64 and 65 fixture tests check exact targets and late failure. Timed /compare uses the current camera or top, front and side projections. The original and draft share a time. Bounds, axes, beams, emitter paths and influence volumes are selectable. These are schematics. They do not prove rendered lighting, surface contact or mesh occlusion.
- Chrome on SwiftShader passed comparison, draft privacy through Apply, masked repair and copy, backup during stalled upload, and report consent, deletion and fresh chat-free copy using mock storage. All 75 Node tests passed. Studio library passed 608 tests with six ignored at two test threads. The first high-concurrency run had a pairing transport failure at node/sharing.rs:436. It did not recur on rerun. A 101-turn unit test compared retained rows and project text with Markdown.
- Remaining gates include rendered frame capture, more parameter types, full scoped command discovery, spatial and masking edge cases and a complete final cross-platform audit.

## Animation inspection checkpoint

The planner now chooses up to two distinct animation windows on the selected block per request. [Examples and costs](../../apps/studio/STAGEHAND.md#time-window-inspection). Original or draft measurements are read-only. An inspection cannot accompany edits. Selection, revision, permissions, duplicate requests and bounds are checked before resubmitting. Five local Chrome checks passed including a 60-second survey and a 40 ms close-up after 41.5 seconds through the loopback server with simulated model replies. Studio library 602 passed with six ignored. The Node suite covers malformed windows and capability gating. No live inference or deployment.

## Integration checkpoint

Active goal — complete the P0–P3 gates below. Local implementation 44eb784 on codex/stagehand-interactive-components integrates clean-room and Temple Builder b9545a0 via a2337ae, including 8c5f400 and the main revision 845797e. Revert 44eb784 to retain the base and previous controls. No release.

- [Planner configuration](../../apps/studio/STAGEHAND.md) covers local Codex app-server, local or hosted API-key planning and dedicated Responses endpoints. Browser and native clients share the loopback planner. Model and credentials stay under server control. Local slash descriptions reach the model for discovery only.
- P0 clipboard denial offers manual selection and Markdown download. P2 /sample 4 17 and P3 /trace 4 17 take 17 offline samples across four seconds on the current selection or visible draft. Scrubbing reads a cached revision. The default window is two seconds with nine samples. The layer and combined samples measure the first pixel and available Value. Numeric block attributes and a focused or unambiguous emitter probe share this time axis. Missing measurements remain gaps.
- Evidence includes 601 Studio library tests passed with six ignored, 65 Node tests passed, an installed Codex isolation handshake without a model turn, and local Chrome with SwiftShader. Chrome exercised typed links, combined parameter and surface preview, undo and redo, 65 edits through the local HTTP planner, trace scrubbing, repair with masked copy and clipboard denial on desktop and phone. Model responses and clipboard behavior were simulated. No live generation, device output or production verification.
- Next gates include P0 consent and report retrieval, P1 camera comparison and recovery on later batch failures, P2 rendered time samples, P3 spatial overlays and richer parameter types. Offline cold-start measurements exclude live input and device rendering. Arbitrary protocols beyond Responses need separate adapters.

## Earlier control checkpoint

Local Studio and planner revision 935d1ac on codex/stagehand-interactive-components. No deployment. Revert 935d1ac to return to 0208097 while retaining transcript masking.

- Open /parameters on a selected block. Adjust exposed writable numbers with the step controls. Preview, cancel or apply. Navigation uses the live typed destination.
- Use /generate or Create surface from this stack to add a uniquely named tab of bound sliders for exposed writable numeric parameters. Combine it with parameter adjustments in one preview and undo. Automatic exposure and color controls remain open.
- Clients advertise context.actionBatches. Prefer bulk commands. For larger plans, validate consecutive offsets and declared totals across up to eight responses of 64 actions each, 512 actions overall, 110,000 bytes and one 65-second deadline. Reject incomplete plans as a unit. Continuations share one invite debit. Each separate repair request consumes another.
- Verification passed for 594 Studio library tests (6 ignored) and 34 planner/access tests. Four local Chrome checks with SwiftShader covered driver navigation, inline adjustment plus surface creation and undo/redo, 65 edits in two responses with one undo, and invalid tint repair with masked transcript copy. Model responses and clipboard were simulated. Live provider behavior remains unverified.

Next steps include broader command discovery, P2 time-sampled previews and isolation, and P3 driver and emitter traces.

## Previous checkpoint

Local integration **b4f706c**, including Builder navigation 514f42f and backend 5945e7f (62889b5 here). This section supersedes the original baseline and first checkpoint below. No deployment. Preserve the separate mainline logo and loading changes during reconciliation.

- **Interaction.** Type /parameters on a block with an exposed parameter. Follow its exact source in Stack, its owner in Inspector or a verified tab, widget and axis on Surface. With a draft pending, finish or discard before following links. Generic shortcuts open panels without retargeting. The card displays values only.
- **Identity.** Crew cap has a single right-facing brim. Studio renders idle, working, review and error states with reduced-motion support. The separate nine-state design study is not fully implemented.
- **Repair.** Retry selected invalid values and references from the original request using a sanitized hint, action number and field. Stop on stale context, permission changes, a repeated hint or three retries. No raw failing payload sent back. Tests use synthetic planner responses.
- **Backend.** POST the transcript action to the projects handler with project ID, current edit token, retained revision and format json or markdown. Only explicitly chat-included revisions are eligible. No new developer role or automatic collection. Never paste credentials into a report.
- **Evidence.** Studio library 586 passed and 6 ignored, hosted projects 21 passed on mock storage. Local Chrome exercised /parameters on the breathing-speed fixture and followed the exact link to driver 4 with unchanged command count. Browser panel suite covers desktop and touch. See [browser regression](../../apps/studio/release/instrument-replica.test.cjs), [navigation regression](../../apps/studio/src/surface/tab_tests.rs) and [repair](../../apps/studio/src/stagehand/repair.rs).
- **Open.** Check browser clipboard fallback, live planner quality, shared registry discovery, adaptive batching beyond 64 actions, editable draft controls and temporary surfaces. P2 and P3 inspection remain proposed. For rollback use the previous interaction checkpoint e5f2e13 in isolation, retaining newer shared work when integrating.

## Objective and evidence

A designer can inspect, refine and share one coherent result per request. The first milestone combines local slash discovery, a selected-block card, driver refinement and Copy transcript. It needs no server change. Start validation recovery and spatial checks in parallel.

Implementation branch `codex/stagehand-interactive-components` starts at local main `845797e`. Clean-room confirmed the same baseline. The live main check failed. No published release is claimed. Baseline Studio Stagehand test run passed 61 tests.

- [Session model](../../apps/studio/src/stagehand.rs) retains up to 100 turns. Publication excludes drafts, draft answers and discarded turns. [Panel](../../apps/studio/src/stagehand/panel.rs) can collapse earlier turns. Existing Original/Preview and undo are the starting point.
- [Sharing](../../apps/studio/src/cloud.rs) already distinguishes the next save from chat in older versions. [Hosted projects](../../apps/studio/release/cloud/projects.cjs) can omit chat. A project share does not grant development consent.
- [Hosted planner](../../apps/studio/release/cloud/stagehand.cjs) instructs and enforces 64 actions per response. Keep that guard while testing multi-response planning. Audit Rust and provider limits before changing any cap.
- Builder reported a move of conversation types and privacy helpers to `extensions/stagehand`. This path was absent from both baselines. Resolve its landing revision before creating any duplicate types. Clean-room reported world floor and grid at zero. Treat mismatched guides as regression coverage.

## Ownership and dependencies

| Owner | Responsibility and next handoff | State |
| --- | --- | --- |
| Stagehand Interaction | Integrate conversation behavior, panel controls, recovery, batch orchestration and acceptance tests. Start with a synthetic transcript fixture. | Agreed with Clean-room and Builder |
| Clean-room | Local/AI selector, grid, rendering and layout primitives. Coordinate panel, composer and panel test edits before merge. | Clean-room confirmed Interaction owns the composer and cards |
| Temple Builder | Spatial facts, operation availability, invite gate, preview integration and shared package types. Supply revision and fixture IDs. | Ownership confirmed. Builder investigating cross-stack navigation |
| Schéma Rework | Proposed engine error contract, bulk transaction support, authorized export by revision and release integration. Confirm boundaries before backend work. | Delivered 5945e7f, integrated as 62889b5 |

Use separate worktrees and build outputs. One writer per shared file. Interaction collects change IDs, checks and remaining gaps here. Keep the existing permission controls and mode placement with their owners.

## Hybrid command protocol

Designers may type natural language or / in the composer. Both paths converge on typed, validated proposals. A local command never sends its arguments to a provider for execution. Never interpret provider output as a shell command or arbitrary palette action. Studio retains the project, focus, editor widgets, history and commit authority.

| Phase | Protocol and components | Acceptance |
| --- | --- | --- |
| P0 | Local registry and slash filtering. Define typed read, navigation, proposal and user-only actions. Document fields, units, examples, permissions, unavailable reasons and extension version. Start with local selection cards and transcript export. | Unknown commands fail locally. Changing mode never changes slash semantics. Reads and navigation create no project revision. |
| P1 | Expose scoped search, describe, inspect, query, propose, validate, diff and preview. Return only relevant schemas and page large results. Add editable ranges, toggles, colors, choices and temporary surfaces. | A designer adjusts a draft by hand, asks for a refinement, opens the right editor and applies once. Cancel leaves the original intact. |
| P2 | Add camera and timeline cards, original vs draft frames, layer and fixture isolation. Pin temporary controls for the session or explicitly save a surface as an instrument. | Switching between chat and Surface retains bindings. Reopen a saved instrument without persisting temporary controls. |
| P3 | Add evaluated driver and emitter cards, signal tracing, reusable typed recipes and contributing-block highlights. | Traces agree with engine samples. Re-running a recipe rechecks permissions, targets and costs. |

**Reference contract.** Resolve project revision, draft identity, fixture ID, one-based layer, block ID, expected behavior and property key together. Block IDs can recur across stacks. Bind the parameter through the existing descriptor, preserve units and distinguish stored values from evaluated output. Stale targets offer refresh. Only Studio supplies widget metadata and permitted actions. A provider can suggest a component kind and reference. Unknown kinds degrade to text. Do not persist live callbacks, clipboard contents or UI hit IDs in transcripts.

**UI contract.** Use stable Stagehand hit keys, tab traversal, visible keyboard focus, narrow layouts and accessible text. Open the actual owner in Stack, Inspector, Driver or Surface. Use a draft-aware adapter before enabling interactive writes. Active-project inline editing can otherwise mutate the wrong document. A displayed draft must identify which editor shows committed values. Group each continuous adjustment and preserve manual refinements across subsequent model requests.

**Context and measurement.** Keep intent, selection, allowed categories, revision and draft summary in each planning step. Fetch relevant trees and older turns only as needed. Track per-task request bytes, model tokens, retries, latency, target coverage and undo integrity against the current hosted flow. Compare the same small edit, deep driver, ambiguous duplicate ID, unsupported command and large rig. Keep permission checks on every tool call.

## P0 — trustworthy answers, recovery and sharing

**Copy and share.** Put Copy transcript in the header, accessible at narrow widths. Copy locally as Markdown in chronological order from retained eligible turns, including collapsed history. Include speaker, full text, status and applied change summaries. Show the count and any known truncation. Disable when empty. Confirm clipboard success only after the write succeeds. On denial offer selectable text or a download. Never upload on copy.

Preview the exact eligible messages before including chat once. Show when older versions remain visible and offer a fresh chat-free copy. Keep unsent text, pending work, discarded drafts, hidden prompts, credentials and raw operations out. For development, separately preview and opt into a redacted report. Return an opaque report ID. Authorized staff retrieve Markdown or versioned JSON by ID, bound to a project revision. No raw link tokens or automatic scene capture. Optional diagnostics include build, turn order, outcome and sanitized attempt codes. Define deletion and expiry before enabling collection.

**Gate P0.1.** Exercise 101 turns, collapsed history, multiline Unicode, discarded and pending work, clipboard denial and a previous chat-bearing save. Compare eligible turns in copied text, preview and saved JSON. Check no network on copy, no history mutation, no private records in a fresh copy and no developer retrieval without authorization or consent.

**Autonomous repair.** Validate on a disposable candidate. For a correctable error return a stable code, failing action, target ID, field, allowed values and revision. Replan from the last valid draft with the original intent and current allowed operations. Show “Adjusting proposal…” and allow cancellation. Proposed budget is three corrections after the initial attempt. Stop early for repeated identical failures, revocation or unsupported operations. On stale state refresh and revalidate targets, never replay blindly. Discard late replies. Keep the prior draft only while its revision remains valid.

**Gate P0.2.** A malformed first answer followed by a valid correction produces one visible suggestion and zero edits before Apply. Test cancellation, repeated failure, changed targets and revoked access. No permission escalation, partial commit or silent omissions. On exhaustion explain the blocker and offer a separately validated alternative if available.

**Spatial and capability checks.** Use stable IDs, world metres, Y up, local rotations in turns and displayed degrees. Resolve parent transforms, actual beam forward, bounds, ground plane and raised guide separately. Derive allowed operations per target. Distinguish unsupported deletion, missing permission and stale selection.

**Gate P0.3.** Place four ground lights around a cube. Check each forward vector points upward and intersects its intended face, including rotated parents. Check base contact against the requested plane. Repeat with a raised placement guide. If geometry is absent, state what cannot be verified. Never infer rendered brightness from transforms.

## P1 — one preview and one undo

- Prefer typed bulk commands. Partition remaining edits by dependencies and cost. Validate each chunk against the accumulated candidate. Repair a failed chunk without duplicating prior changes. Bound total time, memory and attempts. Stop safely on cancellation, revision change or incomplete coverage. Only publish a complete validated proposal. Depends on P0.2 and engine transaction support.
- Compare camera, top, front and side views at the same time and revision. Overlay bounds, axes and beams on demand. Label measured data separately from rendered observations. Offer editable contextual refinements while a draft exists. Keep examples discoverable from the composer. Depends on P0.3 and Builder preview access.
- **Gate.** Exercise 64 and 65 distinct actions and a 300-fixture bulk edit. Fail the second chunk and retry. Verify exact target coverage, no intermediate mutations, one Apply and one Undo restoring the original. Refine one draft twice and compare against the unchanged original.

## P2 — inspect motion and contributions

Request timestamped frames or a short bounded loop with camera, duration, sample rate and resolution. Scrub a fixed revision. Isolate a fixture or layer without editing the scene. Show beam direction, final color and intensity, isolated contribution and combined output. Depends on deterministic engine samples and P1 comparison views.

**Gate.** Sample a known periodic two-layer effect at start, quarter period and wrap. Compare against engine values including masking. Restore playhead, selection and view after isolation. Cancel stale captures on revision changes.

## P3 — diagnose drivers and spatial emitters

Trace a selected block’s evaluated input and output, driver waveform and color swatches. Overlay emitter paths, influence volumes, falloff and receiver response on the same time axis. Preserve independent fixture layers and driver trees. Depends on P2 sampling and stable node identities.

**Gate.** Trace a known animated driver and a receiver crossing a volume boundary. Match samples to published engine values, mark missing samples explicitly and leave authored state unchanged.

## Integration and rollback

Run semantic tests first with synthetic data and output disabled. Verify native and browser copy paths, narrow layouts and offline behavior. Keep hosted tests on mock storage. Record each gate’s revision, tests, limitations and activation separately. No physical output or visual parity claims. Roll back independently to existing sharing, single-response validation or Original/Preview. Preserve saved schema v1 and user history. No release is authorized by this plan.

## First implementation checkpoint

Local branch codex/stagehand-interactive-components on 845797e. Type / to filter the local registry. Try /parameters, /stack, /inspector, /surface and /copy. Select a driven Value owner and enter /range Value 20% to 80% or use /animate on an undriven property. These use the same validated draft flow in both modes.

Verified 68 Stagehand tests with Rust 1.96.0, Studio formatting and offline wasm32-unknown-unknown library check. Browser packaging, clipboard permissions and animation playback remain unverified. Copy targets Windows and web. Parameter cards show up to eight properties. Editor links open the current Studio selection. Direct controls, pinned surfaces, provider tool discovery, automatic retries and developer export remain planned. No release.
