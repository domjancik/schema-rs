# Shared authoring and installation API

Use the authenticated engine origin. Device portal requests use the existing login cookie and same-origin POST rules. Native direct requests use the configured access header. In the WebAssembly binding, `BrowserEngine::request` dispatches History and Performance to the same session as native.

## Project data

Send through `POST /api/command` at the authored revision.

```json
{"expected_revision":12,"command":{"type":"set_authoring","authoring":{"version":1,"show":{"cues":[]},"led":{"fixture-1":{"form":"ring","count":12}},"extensions":{"bundle_extras":{"demo":true}}}}}
```

`project.authoring` is optional and defaults to absent. `authoring:null` clears it. Show and LED payloads are optional JSON objects. Unknown keys within them and additional keys within the authoring envelope are retained. Use `extensions.bundle_extras` for application extras; these travel inside the bundled project. Native split saves carry the authoring envelope in layout. A content-only save preserves the previously saved layout. The envelope is capped at 1 MiB. Existing projects need no migration to load. A single command or Batch records one undo transaction when it changes the project. Continuous gestures can use preview updates and commit once.

## History and preview capture

`GET /api/history` returns `{"revision":12,"entries":[{"offset":0,"current":true,"label":"Initial retained state","fixtures":1}],"checkpoints":[{"name":"Soundcheck","project":"Show","fixtures":1}]}`. Entries include relative offsets. `POST /api/history` accepts these actions and returns `{"revision":13}` on success.

```jsonl
{"action":"create","name":"Soundcheck","expected_revision":12}
{"action":"remove","name":"Soundcheck","expected_revision":12}
{"action":"restore","name":"Soundcheck","expected_revision":12}
{"action":"undo","expected_revision":12}
{"action":"redo","expected_revision":12}
```

Checkpoints are immutable while named. Restore keeps the current output configuration and records one undo transaction when the project differs. This history endpoint rejects undo/redo steps that would change output configuration. While a preview lease is active its History mutations return 409; reads continue.

`POST /api/preview` adds a capture action to [Preview v1](installation-preview-api.md).

```json
{"action":"capture","lease":"<lease>","expected_revision":12,"seq":3,"name":"Draft","targets":[{"fixture":"fixture-1","layer":0}]}
```

Omit targets to capture the entire draft. Explicit targets copy only those draft layers over the authored project. Capture creates a named checkpoint and advances the revision without changing the authored graph or creating an undo entry. The lease is renewed and rebased onto the returned revision. Continue with the same lease and the same accepted sequence, using the next sequence for an update. Commit, Keepalive and Cancel retain their original contracts. Capture success resembles `{"version":1,"revision":13,"active":true,"expires_in_ms":15000,"seq":3}`.

## Performance

`GET /api/performance` returns `{"version":1,"revision":12,"gains":{},"parameters":[]}`. POST to the same path, which returns the same status shape. Gain entries have `gain` and `releasing` fields keyed by fixture ID. Parameter entries have `target`, configured `value` and `releasing` fields.

```jsonl
{"action":"set_gain","fixture":"fixture-1","gain":0.5}
{"action":"release","fixtures":["fixture-1"],"duration":0.5}
{"action":"capture","fixtures":["fixture-1"],"name":"Fader trim","expected_revision":12}
{"action":"promote","fixtures":["fixture-1"],"expected_revision":12}
{"action":"set_parameter","target":{"fixture":"fixture-1","layer":0,"node":2,"behavior":"Modify.Look","key":"Gain"},"value":0.5,"expected_revision":12}
{"action":"release_parameters","duration":0.5}
{"action":"capture_parameters","name":"Look trim","expected_revision":12}
{"action":"promote_parameters","targets":[{"fixture":"fixture-1","layer":0,"node":2,"behavior":"Modify.Look","key":"Gain"}],"expected_revision":12}
```

Omit fixtures or targets to select all active overrides of that type. Gain and numeric property overrides are transient and hold on disconnect. Gain is applied at output. Numeric properties override the evaluated setting, including when an existing driver is present. Release blends back over scene time. Blackout continues to govern output. Capturing writes a named checkpoint and leaves overrides active. Promoting writes one authored transaction and removes only the selected overrides. Parameter capture and promotion require held, undriven properties. Driver bindings and unselected overrides remain in place. Restoring or replacing the project ends live overrides. Session reopen starts with neutral performance state.

## Protected startup

`GET /api/startup` returns `{"version":1,"generation":0,"current":null,"previous":null}`. Using the current authored revision and startup generation, publish an immutable copy of a named checkpoint. After publication current resembles `{"name":"Soundcheck","source_revision":12}`.

```jsonl
{"action":"publish","name":"Soundcheck","expected_revision":12,"expected_generation":0}
{"action":"rollback","expected_generation":1}
```

POST returns the same status shape with an incremented generation. Rollback swaps current and previous, including a previously unpinned selection. Neither action changes the running project. On normal startup, the protected selection takes precedence over recovery autosave. An explicit fresh or resume mode takes precedence over the selection. The host loads the protected selection with output disabled and a fresh playback clock. Autosave, editor commit and checkpoint deletion do not retarget it.

An HTTP 409 calls for a refreshed revision/generation or a closed preview lease. GET is the capability probe. The new engine stores show data as opaque authoring metadata. Cue evaluation, follow/Hold, per-attribute cue masks, macro execution and LED recipe generation are still client-owned in this revision.
