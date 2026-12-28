# Timeline host contract

Use timeline::load(project.authoring.as_ref()) to read a version 1 Library.
Absent data means an empty library. Use timeline::store and one revision-checked
SetAuthoring for each completed authoring gesture. Keep the existing Authoring
as the starting point to preserve Show, surfaces, asset IDs and bindings.
The project, history, session and portable bundle retain the definitions.
Playback starts inactive on reopen. A document never triggers Play on load.

Timeline and asset map keys and clip/lane IDs are stable ASCII letters, digits,
underscores and hyphens (1–128 bytes). Renames affect display names only.
Copying a clip retains its source. Library::make_independent(parent, clip,
new_id) copies the referenced timeline definition and changes that clip's
reference. Descendants remain linked. The library rejects recursion, more than
16 levels and expansions over 4096 timeline, clip and lane visits per root.

## Time and controls

The host advances EngineSession independently from painting. The engine's
existing frame delta limit of 250 ms and global pause apply. Select chooses a
root and cues the first frame. Play runs it, Pause freezes it, Stop disarms
automation and clears manual overrides. Seek takes seconds. Loop uses a
half-open interval. Root tempo starts at 120 BPM and changes at each Tempo.at.
Use beat_at and seconds_at for snapping and display. Beats are quarter notes.
Tempo changes do not stretch recorded media or rewrite key timestamps.

A clip is active from start inclusive until start + duration exclusive. Its
local source time is offset + (parent time - start) × rate. A loop wraps at
source duration to zero. Otherwise the source falls silent at its end.
Clip rates and audio gains multiply through nesting. A parent evaluates lanes
in order then active children in order. Later values for the same ParameterRef
win. Unresolved targets are reported. Float and integer lanes can interpolate
linearly, with rounding for integers. Other types hold discrete values. Keys
extend to the edges of the definition.

A lane with just a stack maps normalized output into the public range. With
keys, the current curve value replaces the upper endpoint. The stack uses
the existing evaluator at local time. The first version accepts clock-locked
LFO, Value, Clamp, Invert, MapFromTo, MapTo, Shape, Steps, Add and Multiply.
Stateful, scripted and driven modulation stacks are rejected on save. No
pre-roll or arbitrary replay occurs. Lane keys are in the descriptor's public
units. Use Override and Release for temporary takeovers. A live drag or held
button supersedes the lane. Cancel returns to the current value. The existing
authoring gesture End still commits an edit. Blackout remains downstream.

GET /api/timeline returns a Snapshot. POST accepts the serialized Control and
returns a Snapshot. Examples are {"select":"main"}, "play", {"seek":2.5},
{"loop":[2,6]}, {"loop":null}, "pause" and "stop". Use ordinary authenticated
editor access. Restricted instrument grants cannot control transport.

## Audio

A nonempty Asset.resource points into Bundle.resources, subject to the shared
256 resource / 8 MiB total cap. Empty means explicit host media. Resolve the
asset with timeline::media_path(id) under the project folder, reject symlinks
and keep missing media silent with a visible player error. External media is
outside the bundle and needs explicit import or relinking. Never open network
addresses from project data.

Use EngineSession::sync_audio after advance, or inject a Send AudioPlayer in
server::Runtime::start_engine_with_audio. The default standalone host has no
decoder attached. sync must enqueue a complete desired frame without blocking.
Retire voices absent from that frame. Voice.path is the full instance path.
Voice.offset is current media seconds. Seek, loops and definition changes
advance epoch for resynchronization. The player is responsible for decoding,
buffering, device clock compensation, silence on disconnect and teardown.
Only the show host should play by default. Local audition is opt-in and uses a
separate player. The engine never enumerates or starts a sound device.
