# Restricted instrument controllers

Use `remote::scope_targets(&project, &scope)` for the grant preview and
`server.issue_scoped_token(owner, origin, &project, scope)` for approval.
Keep tokens in memory. Use the existing restricted bearer and allowed origin.
Read `GET /api/remote/instruments` before sending any commands to the same path.

| InstrumentScope | Snapshot | Allowed operations |
| --- | --- | --- |
| Surface (default) | Enabled authored surface stack and referenced public rows | Play approved widget IDs only |
| Instrument(instance) | Instance ID and its remotely writable exposed rows | Typed edits, gestures and buttons on the approved set |
| Parameter(reference) | One remotely writable row | Same parameter operations for that row |

The existing explicit target-list API still works. The approved set never grows
automatically. Removed or incompatible definitions invalidate approval. A layout
or action change invalidates Surface access. Reissue when changing documents.
Surface approval requires every reference to be eligible, including meter reads.
Setup and other local-only targets stay local. The public layout contains the
stack name and widget structure, normalized references and authored actions.
Use `surface::snapshot_descriptors(&snapshot)` with the full snapshot for shared
Rust layout and display. Private locator fields are empty.

## Playing a surface

After SDK refresh, use the numeric node ID (positive u32) from snapshot.surface.
Call client.beginWidget(id), client.updateWidget([x,y]) and client.endWidget([x,y]).
Both coordinates run from 0 to 1. X increases to the right and Y upwards.
Sliders use X. The engine resolves the curve, bounds and targets. For a button,
use client.pressWidget(id) and client.release(). On pointer loss call client.cancel().
The host resolves the action from its approved copy. Read widgets cannot send edits.

The POST body uses action `widget`, widget, event, expected_revision and a strictly
increasing sequence from next_sequence. Begin/update/end take position [x,y].
Press/heartbeat/release and cancel omit position. After begin or press include
start_sequence equal to the first sequence for that interaction. The SDK renews
stationary controls. Inactivity expires transient input after two seconds.
Persistent buttons act on the press edge. Release does not undo a persistent edit.

One active Surface pointer per grant. Separate grants may preview disjoint
targets. An occupied axis rejects the entire XY preview. End commits changed
axes in one history entry. Refresh after a competing revision instead of
replaying a stale drag. A matching held button can still release after an
independent parameter commit. Continue pumping the server while paused.

Run tests/instrument_continuous.rs and tests/instrument_transport.rs explicitly
with --ignored --test-threads=1 on a disposable capture-only host, and run
node --test tests/instrument-sdk.mjs for the SDK.
