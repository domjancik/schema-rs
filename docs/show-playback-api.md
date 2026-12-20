# Shared Show playback v1

Use `GET /api/performance` and `POST /api/performance` through the existing authenticated host or the same route in `BrowserEngine::request`. On desktop, use `EngineSession::performance`. The `show` field in the response signals availability.

```jsonl
{"action":"go","expected_revision":12}
{"action":"back","expected_revision":12}
{"action":"jump","index":2,"expected_revision":12}
{"action":"hold","held":true}
{"action":"hold","held":false}
{"action":"release_show","duration":0.5}
{"action":"apply_macro","id":4,"value":0.6,"expected_revision":12}
```

The status includes the existing `version:1`, `revision`, `gains`, and `parameters` fields and a `show` object. Example after starting cue zero:

```json
{"active":true,"current":0,"name":"Intro","next":1,"held":false,"progress":0,"follow_in":2.5,"releasing":false,"error":null}
```

Indices are zero-based. GO starts cue zero when idle and otherwise advances by one. Back selects the previous cue. Jump selects an explicit index. Invalid indices and invalid targets fail without advancing. Timing uses the host's engine clock and freezes while the engine is paused. Hold suspends the follow countdown while the active fade continues. Manual navigation stays available during Hold. A follow of zero disables automatic progression. Release blends back to the live authored graph and stops follow.

Cues use authored `authoring.show.cues`. Each cue needs a name and an `items` map keyed by stable fixture ID. Each item is either an L1 Stack or `{"layers":[Stack,null],"managed":true}`. A full recall uses the explicitly supplied layers and leaves unlisted fixtures/layers on their current playback graph. `null` clears the listed layer immediately. Positive `fade` wraps existing enabled source and destination layers in the existing `Transition.Fade` block. Mid-fade navigation keeps the outgoing graph running. `follow` is seconds after the fade. `managed` remains editor metadata.

Dim uses `Value` for both authored intensity and driver endpoints. On load, a driven or non-default `Value` wins over a legacy `Amount`. Otherwise the old `Amount` and its driver and range become `Value`. This also applies to saved cues. For standalone Show JSON, call `model::normalize_show` before editing.

Mask bits are 1 for intensity Value, 2 for direct color, 4 for XYZ position, and 8 for the intensity driver and its range. Mask 15 uses full-content recall. Other masks project L1 onto the corresponding unambiguous blocks in the current and incoming graphs. They resolve the destination of an active Fade recursively. Intensity without bit 8 preserves the current Value driver and updates its range to `[0, amount]`. Bit 8 copies or clears the Value driver and explicit range from the cue. Partial recall requires the corresponding creator or modifier blocks. It rejects ambiguous structures, and driven color or position properties. Rust clients can use `show::project_cue` to obtain explicit layer edits before submitting them.

Playback is transient. It evaluates on a separate graph while authored evaluation continues. Authored content, undo, and checkpoints remain independent. Checkpoint creation/removal leaves the active cue running. An authored graph edit or plugin registry change releases the playback graph on the next evaluation. A restored session starts idle. Authored blackout, manual channel testing, output focus, and installation preview take precedence on their respective output paths. The stage dispatches only Fade adoption. Fixture gain remains independent of the cue graph. Numeric live overrides address authored block IDs. Cue-local control remapping for IDs in transition branches remains open.

## Macro projection

`show::project_macro` reads project-wide `authoring.show.controls` and produces a single Batch. `apply_macro` applies that batch as an explicit authored edit. Macro IDs are unsigned integers and normalized inputs are 0–1. Links target a fixture, layer, node ID, behavior and field. Bounds may descend. Supported fields are `prop:<key>` for a numeric property, `min:<key>` and `max:<key>` for existing driver endpoints, and `component:<i>:prop:<key>` for a zero-based XYZ component. Missing driver endpoints start at `[0,1]`. The engine validates the full edit before commit and preserves existing driver trees. `home` is retained as editor data. Cue-local macros and transient macro application remain open.
