# Block families

Studio reads the engine catalog. A family has a stable key and a zero-based integer Mode. Use options.Mode for labels and mode_properties[Mode] for controls. Show Mode first. Keep all properties, drivers and endpoint ranges on disk, including inactive ones. Inactive drivers do not run. Switching mode starts fresh internal effect state on the next evaluation.

| Picker | Saved key | Modes or migration |
| --- | --- | --- |
| Map | Modify.Value.Map | MapTo defaults to a 0–1 source. MapFromTo keeps its source endpoints. |
| Edge | Modify.Value.Edge | Rising, Falling, Both |
| Controller | Create.Value.Control | Controller.Value keeps its index, label and Learn, with Default 0 |
| Distance | Spatial.Distance | Value.Distance requires a fixture. Without Fixture Only, an empty reference uses Position. |
| Position | Create.Position | Vector, XYZ |
| Rotation | Create.Rotation | Vector, XYZ |
| Flash | Create.Color.Flash | Timed, BPM, Beat |
| Pixel Pulse | Create.Color.Pixel.Pulse | Continuous, Cannon, Manual |
| Pixel Distance | Create.Color.Pixel.Distance | Point, Axis, Plane. Old Plane defaults to Y. |
| Set Global Color | Assign.Global.Color | Global.Set.Color enables Pass Through. Assign consumes local color. |
| Expression | Script.Value | Value.Expression becomes Code with Keep Last enabled. Existing scripts keep strict error behavior. |

Use model::family_alias for personal references and model::normalize_show for detached Shows. The engine handles typed nodes, palette keys, ScenicScript, session history, project folders and bundle contents. Read old names at import. Always export canonical keys. Legacy Flickerize, Shapes ResourceMode and the FilePicker test widget are absent from the picker. Old stacks remain executable. Radius remains available and accepts audio modulation.

To create an upgraded copy run `schema-rs migrate-project OLD_FOLDER NEW_FOLDER`. Use a new destination. This copies the authored folder, opaque Studio extras and any migrated legacy session. Active host autosaves, machine settings and deployment data stay with the host. The copy retains the project identity and loads with output disabled.

## Playback changes

- PanTilt now writes Pan to rotation X and Tilt to Y, as the Pan and Tilt DMX sources expect. Check old patches that manually compensated for the former Y/Z layout. A Channel source can read a numbered slot like Frost.2. A plain name selects slot zero if the channel is a slot map. Exact flat keys take precedence.
- Follow uses horizontal distance for elevation. Local pixel distance can use the fixture without a target.
- Interval and BPM flashes cover the whole mapped bank. FFT pixels interpolate across the band range. Blur uses a centred circular window, visiting each pixel at most once per window. Color Clamp preserves alpha. Paint uses straight-alpha source-over compositing.
- Delay retains its oldest sample while reducing temporal resolution when capacity is reached. Repeat ends recording at its limit. Each has a conservative 12 MiB sample budget and reports pressure through diagnostics. The whole session still has a separate 64 MiB limit. A large project with several recorders may reach that limit.
- Repeat, Running Map, Delay, Paint, Integrate and legacy Flickerize no longer advance their histories repeatedly at a frozen timestamp. Newly inserted Smooth blocks have positive rise rates. Saved explicit zero rates remain zero.
- Recalls compare destination graphs, including the destination of an active fade. A new look can share a name with the current look without being skipped.
