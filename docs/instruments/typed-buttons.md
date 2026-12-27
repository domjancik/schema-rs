# Typed controls and buttons

Use `parameters::suggest_definition(node, key)` to prepare an exposure. Absent properties use the current behavior default. Exposing materializes that base in the same undoable command. The owner stores a stable reference and reset value. Read `Descriptor.kind`, `typed_default`, `typed_value`, `options`, `writable` and `reason`. The session catalogue includes accepted previews. The project catalogue remains authored.

| Kind | Public payload |
| --- | --- |
| float | Number in public units, including Hz for breathing speed |
| integer | Whole number. Continuous gestures round to nearest |
| bool | JSON boolean |
| enum | Zero-based index into options |
| color | Hex RGB or RGBA string with leading # |
| vector | Three numeric coordinates |
| string | Text |
| json | Structured property data such as emitter references or selector slots |

Use `ParameterEdit::SetTyped` for a complete value. Legacy `Set` and continuous gestures remain numeric. A scoped grant now permits typed reads, edits and buttons for the specific exposed references it lists. Only grant references whose full contents and edits the controller should have, including any text or script parameters. Components are edited by writing their containing value or by targeting a button at the component. Component drivers prevent whole-property edits.

## Surface and Note actions

A surface Button uses Target and Action. A controller Note uses `bindings::Target::Button { reference, button }`. Both share the same Button payload. Examples follow.

```json
[
  {"action":{"hold":{"value":0.9}}},
  {"action":{"toggle":{"a":0.2,"b":0.8}}},
  {"action":{"step":{"delta":-0.05}}},
  {"action":{"set":{"value":true}}},
  {"action":"cycle"},
  {"action":"reset"},
  {"component":3,"action":{"step":{"delta":0.1}}}
]
```

Component indices start at zero for XYZ and RGBA. Color components use 0 through 1 with 8-bit rounding. Step clamps at descriptor bounds. Toggle switches from A to B and otherwise selects A. Cycle wraps named numeric enums or flips booleans. Old surface Action strings of "reset" still load. Use `parameters::validate_button` before saving an action to validate payloads against the actual stack, including both toggle states.

Give each independent press a unique owner. Send down and up through `EngineSession::parameter_button`. The down edge commits persistent changes once. Release has no edit and can carry the pre-press revision. Hold overlays evaluation until up or cancellation, with no heartbeat or history. Call `cancel_parameter_buttons(owner)` on capture loss. Releasing one control leaves other owners alone. Independent single-parameter edits preserve holds. Structural edits, undo and recalls can invalidate them. Hosts must cancel on loss, even while paused.

For Note input route through the original MIDI and bank runtime. Note-off, velocity-zero Note-on, disconnect and bank loss release momentary ownership. Assignment setup uses `bindings::assign`. A Note has no pickup range. Use a separate binding per increment and decrement control. Read accepted values from the session after each edge.

Tests use synthetic input and disabled output. Catalog coverage checks definition availability for every default key. It does not establish that every behavior reads every field dynamically. Settings which require compilation, resource loading or structural changes should use persistent edits.

## Restricted phone controllers

Read `GET /api/remote/instruments` before editing. Each assigned row includes kind, options, typed_value (accepted), typed_authored, typed_default, button_actions and component_actions. Read-only rows offer no actions. The scalar fields remain available for numeric controls only. No full node, fixture or project is included.

Use the instrument SDK with the host origin and a scoped token kept in memory. Call `await client.refresh()`, then `await client.setTyped(target, value)` for complete values. Bind `client.press(target, button)` to pointer down, `client.release()` to pointer up and `client.cancel()` to capture loss. An early release waits for its press. One press per grant is supported. The SDK renews a press every 500 ms until release. Disconnect stops renewal. Loss expires after two seconds of host monotonic time, including while paused. Grant replacement or revocation invalidates presses immediately. Only the hold action changes temporary output. Persistent button actions commit once on press and cancellation releases ownership without undoing the change.

For direct HTTP clients send the target, expected_revision and current next_sequence as sequence on every new action. POST to the same route with action set_typed and value, press and button, or heartbeat or release and press_sequence. The press_sequence is the original down edge's sequence. Always read back the latest revision and sequence. After a conflict refresh before acting again. Do not replay an edit automatically. Heartbeat and release may use an older revision only for the original surviving press, with matching grant, target and press sequence and a new sequence. They cannot edit authored values.
