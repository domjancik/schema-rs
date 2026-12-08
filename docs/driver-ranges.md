# Saved driver endpoints

In Studio, a driven property shows its source, two endpoints, and its effective value in the property row. Click the source to open its driver stack. In Schémaboy, the same endpoint pair replaces the value strip. Tap a field or use left and right in Edit mode to select an endpoint, then use the encoder to adjust it.

Drag the 0 or 1 handle to scrub an endpoint, or enter an exact number. Enter or pointer release commits one revision-checked change. Escape cancels a draft. Reversed and equal endpoints are valid. The property menu offers **Use default mapping**, which clears the override and leaves the driver connected.

Without saved endpoints, drivers retain their existing mapping. An explicit range clamps the driver's scalar output to0–1 and interpolates `from + (to - from) * input`, then applies the existing destination conversion (integer rounding or boolean `>0.5`). The owner still evaluates before the driver writes the value used on its subsequent update. Editing only the endpoints keeps that prior latch, avoiding a temporary return to the stored literal. Endpoints must be finite and within±1e9. Destination-specific runtime behavior still applies after the property value is supplied.

Replacing a driver preserves its endpoints. Removing the driver deletes its endpoint metadata and returns to the owner's stored property value. Promoting a surviving child into the same driver slot retains endpoints. Moving a whole driver out removes metadata from the old owner. Copy/paste, authored project/layout/content data, portable bundles and session undo/redo retain attached ranges.

The JSON field belongs to the owner node. It is optional and omitted when empty:

```json
"driver_ranges": {"Period": [0.1, 8.0]}
```

The existing `drivers` map is unchanged. The command is:

```json
{
  "type": "set_driver_range",
  "fixture": "fixture-1",
  "layer": 0,
  "node": 1,
  "key": "Period",
  "range": [0.1, 8.0]
}
```

Use the same target with `type: clear_driver_range` and omit `range` to restore default mapping. Both operations are undoable.

Use the normal command envelope's expected revision. The owner must already have that numeric/boolean driver attached. Invalid or orphan metadata is rejected atomically. Static Seed remains excluded from drivers.

ScenicScript imports/exports the optional reserved `driver ranges` field:

```yaml
name: Slow movement
stack:
  Create.Value.LFO:
    driver ranges:
      Period: [0.1, 8]
    Period:
      Create.Value.LFO: {Period: 12, Type: Sine}
```

`Engine::driven_property(fixture, layer, node, key) -> Option<&serde_json::Value>` reads the last typed, latched value for an attached property driver, including Director and nested driver owners. It returns None before evaluation or after removal. It is a synchronous host accessor and adds no frame telemetry. A caller implementing freeze-on-clear can read that value and explicitly submit a property write alongside driver removal. Studio uses the established authored-value fallback on removal.

Existing saved nodes decode an empty map, with no change to their values, sessions or history. This is additive to version2 storage. Older engines reject the new field instead of silently discarding it. Rust hosts constructing `Node` literals add `driver_ranges: Default::default()`.

Focused verification uses `cargo test --test driver_ranges`, `node --test tests/block-edit.test.cjs` and the isolated browser flow:

```powershell
python tests/artnet_routing_smoke.py --binary path/to/schema-rs.exe --test driver-ranges
```

Set PLAYWRIGHT_MODULE to the installed Playwright module path. The runner binds a disposable loopback host, keeps live output disabled and shuts it down after the test. Coverage includes owner/driver inspector editing, mapped output, page reload, clearing and undo.

## Oscillator clock modes

**Clock-locked** is the default. The oscillator divides total engine time by the current Period, then takes the fractional phase. This keeps oscillators with the same Period aligned. Editing or driving Period can move the phase immediately.

**Continuous** starts a new oscillator at phase zero and advances its own phase. When Period changes, elapsed time uses the previous rate and future time uses the new rate. The engine pause freezes both modes. Continuous phase and the current rate are saved in session checkpoints. A gap in evaluation, such as a bypassed block, advances by at most one normal engine step on return. The setting preserves phase across period changes. Changing the wave shape can still change the output immediately.

```yaml
Create.Value.LFO:
  Type: Sine
  Period: 2
  Clock mode: Continuous
```

The next editing phase is to test these controls on selected stack cards, using Schéma Play's inline controls as a reference. Validate focus, scroll and block drag behavior first. Keep the dependency on the same typed widgets and engine commands so project history is consistent across views.
