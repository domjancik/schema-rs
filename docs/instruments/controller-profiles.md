# Controller profiles

The engine reads the immutable defaults from `src/bindings/profiles.json`. These are synthetic MPD218, historical LPD8 and generic gamepad examples. Confirm channel and address mappings against the actual preset before use.

## Custom desk example

```json
{
  "version": 1,
  "id": "my-desk",
  "label": "Desk",
  "matches": ["Desk MIDI input"],
  "extent": [4, 2],
  "controls": [
    {"id": "speed", "label": "Speed", "xy": [0, 0], "size": [2, 2], "channel": 2, "message": {"absolute": 71}},
    {"id": "trigger", "label": "Flash", "xy": [2, 0], "message": {"note": 40}},
    {"id": "stick", "label": "X", "xy": [3, 1], "message": "axis", "axis": 0}
  ]
}
```

Use stable profile and control IDs. Labels, grid positions and input addresses can change independently. A project stores the selected ID and custom definitions in `authoring.extra.controller_profiles` version 1. Existing projects with no selection use the first bundled profile for the replica. For a connected input call `resolve_profile`. Explicit selection wins. Otherwise the trimmed case-insensitive identity must match exactly one profile. Prompt on a tie or missing match. No device enumeration is performed.

Use `profiles(None)` for immutable IDs and `profiles(authoring)` for the full list. Parse with `Profile::from_json`. To copy a built-in, clone it, change the ID and label and clear or replace recognition matches. Pass `ProfileEdit::Import`, `Replace`, `Delete`, `Select` or `Automatic` to `profile_edit` and submit the returned command against the revision used to prepare it. Import leaves selection unchanged. Deleting the selected custom profile clears selection. Remove assignments and bank references before deleting controls.

Grid coordinates start at zero in the upper left. Default size is one cell on each axis. MIDI channel defaults to 1 and runs through 16. CC and note addresses run from 0 through 127. Axis indices start at zero and `axis_at` normalizes signed input from −1 through 1. MIDI Learn consumes a packet without applying its value. Forward only input events, with connection generation and increasing sequence attached at ingress.

Before replacing a banked input, send `Change::Loss` to its old bank device. Use `MidiInput::switch_profile` to release fixed routes and advance the generation. Discard queued old packets, refresh bank selection and rearm pickup. The host owns physical ports and connection lifetime.
