# Choosing between running stacks

The block library groups operations under **Create**, **Modify**, **Combine** and **Action**. Filter by tags for topics such as Spatial or Audio. Identifiers such as `Assign.Content` and `Transition.Fade` stay stable.

Use **Combine → Select** to route a complete input bank. The inputs keep running. For example, advance through three looks by sending rising edges to Advance, or drive Value with a Counter or Fixture Index.

```yaml
name: Three repeating looks
stack:
  Combine.Select:
    Mode: Index
    Wrap: true
    Value: {Create.Value.FixtureIndex: {}}
    in:
      - Create.Color: {Color: '#72dec2'}
      - Create.Color: {Color: '#ffaa33'}
      - Create.Color: {Color: '#7733ff'}
```

- Index starts at zero. Normalized divides 0–1 into equal regions. Blend interpolates adjacent banks using Shape. Crossfade retains its dedicated Fader.
- Threshold uses the last ordered threshold at or below Value, falling back to the first input. Missing entries default to the input index. Audio power and BPM instead use the owner's Power or BPM as the missing threshold. Audio power waits Wait seconds between decisions. Beat advances on accepted beats. These modes use audio slot zero and return an empty bank when analysis is unavailable.
- Advance steps once per rising edge and Reset returns to the first input. Alternate runs on Period with optional Skip, Pause, Reverse and Random. Channel uses the patch offset and Controller uses the last controller index, both modulo the number of inputs.
- Duration blends between discrete choices in seconds. Zero switches immediately. During a blend the outgoing input supplies discrete attributes until the blend completes.

**Combine → Switch** matches a group or fixture ID per input, with the last input as fallback. Time uses local HH:MM and chooses the most recent start including the previous day. Cases and Thresholds are ordered by input slot. Null entries use the block defaults.

**Combine → Priority** selects the latest changed bank, the highest level or the first or last active input. Level uses the largest absolute scalar or RGB component. Alpha alone never activates a bank. Latest can ignore zero changes with AvoidZero. The other modes use Threshold and Release, which holds the selected index while every input is inactive.

## Independent sources

Counter counts rising edges, wraps or clamps between Minimum and Maximum and supports decrement and reset. Fixture Index reads project order, group-local order or channel offset, all zero-based. A nonmember has no group index. Clock provides seconds since midnight, normalized day or an individual time component. Audio BPM and Controller Index expose their provider values to any driver.

## Loading older work

Pick.Alternate, Pick.Audio.Beat, Pick.Audio.Power, Pick.BPM, Pick.Channel, Pick.Controller and Combine.Crossfade load as Select modes 4–10 respectively. Pick.Group and Pick.Time load as Switch modes 0 and 1. Pick.LTP loads as Priority mode 0. Migrated Time uses Strict to preserve the original ordered, strictly-earlier comparison. Old input condition drivers are retained but their latches do not replace the static conditions, matching the old evaluator.

Migration runs when reading data. Saving writes canonical names. Duplicate palette entries created by merging different old identifiers collapse to the first occurrence. Back up a file before saving if an older application still needs to open it.
