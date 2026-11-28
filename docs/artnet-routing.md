# Art-Net destinations and multi-universe fixtures

Open the Output panel, then **Connection** to add named controller destinations and choose universe packing. Use **Patch** to select a destination/universe, inspect grouped fixture channels and drag a fixture to its address. Fixture setup also exposes **Output destination**. A fixture keeps its identity, pixel positions, layers and drivers across every universe in its footprint.

## Packing and addresses

`fixture.universe` is the actual zero-based Art-Net port-address sent in the packet (0–32767). `fixture.address` is a one-based DMX channel. A controller configured to receive universe 1 must receive packet universe 1. No implicit +1 conversion occurs.

`channels_per_universe` is either 512 (existing default, contiguous bytes) or 510 (170 RGB pixels). After the usable range, bytes continue at channel 1 of the next universe. The encoded pixel/model stream is never restarted. 510 packing reserves channels 511–512 as zero padding. RGBW normally uses 512 channels (128 pixels). In contiguous mode a model/pixel can cross a boundary, which is appropriate only for receivers that consume that layout.

For WLED Multi RGB, configure the controller DMX start address to 1 and use 510 packing, with RGB fixtures starting on channels 1, 4, 7, etc. The three strips are consecutive portions of that controller's combined LED index space. The fixture start address describes its location within this shared stream, not a separate controller DMX start setting. Set WLED's LED buses/segments to match the physical ordering. Multi RGBW needs 512 packing and four-channel alignment. WLED dimmer-plus-pixels, effect and segment-effect modes have additional headers/mappings and are not automatically inferred from these two capacity settings.

Collision checking covers every occupied channel across the complete spill, separately per destination. IDs must resolve to configured destinations. Endpoints must be distinct numeric unicast IPv4:port values; use one destination ID for fixtures sharing a controller. Invalid edits, overflow past universe 32767 and collisions are rejected atomically. The existing maximum is 512 pixels per logical fixture, 512 fixtures and 262144 total encoded channels. Larger installations require profiling and explicit limit changes.

Dropping on a free slot requests that exact address. Dropping on another fixture inserts before that whole logical fixture and repacks all fixtures on the selected destination from its first universe/channel 1 in one undoable batch. Review resulting physical addresses before enabling output.

## Stored data

The existing `output.target` remains the default destination. A missing/empty fixture `output` selects it. Optional routing fields decode with defaults in older saved projects, layouts, bundles, sessions and historical undo/redo entries. This is an additive version-2 model extension. An older engine will reject the new fields, so upgrade a receiving engine before transferring routed projects.

Example output config, deliberately disabled and using documentation-only IPs:

```json
{
  "enabled": false,
  "target": "127.0.0.1:6454",
  "fps": 30,
  "channels_per_universe": 512,
  "destinations": {
    "half-ring-a": {"target": "192.0.2.10:6454", "channels_per_universe": 510},
    "half-ring-b": {"target": "192.0.2.11:6454", "channels_per_universe": 510}
  }
}
```

Each fixture uses the existing structure plus `"output": "half-ring-a"`. The normal `set_output`, `set_fixture` and `batch` commands carry these fields with expected-revision protection. Routing edits remain undoable. Native network output sends the separately captured frames on the existing output thread, with one sequence number for a published frame. A failing destination reports an error and does not stop attempts to the others. All destinations share the configured FPS and global output enable. Open DMX USB continues to send only the selected universe of the default destination. Manual channel-test sliders also address the default destination.

Capture consumers read default packets from `snapshot.universes`, and named packets from `snapshot.destination_universes[ID]`. Named values are never flattened together by universe number. The browser host produces the same captures for preview and editing. Physical packet transmission belongs to the native host.

Portable copies include routing configuration. The transfer manager's explicit project load retains the receiving installation's output configuration, so configure matching destination IDs there before loading a routed project. Receipt/staging is inert.

## Kfir Burnerot mapping

Working assumption: six WLED controllers, one per half-ring, each driving inside/front/back RGB strips of 360 pixels. Each controller has its own destination ID, 1080 pixels, 3240 usable channels and seven adjacent local universes. All six may reuse the same local universe numbers. With start universe 1 and DMX address 1:

| Logical strip | Pixel indices (zero based) | Start | End |
| --- | --- | --- | --- |
| Inside | 0–359 | U1:1 | U3:60 |
| Front | 360–719 | U3:61 | U5:120 |
| Back | 720–1079 | U5:121 | U7:180 |

Repeat this mapping on six independent destination IDs. Final controller addresses, actual WLED modes, bus order and performance remain installation checks. The simulated acceptance test evaluates 18 logical fixtures/6480 pixels with no collisions or diagnostics. Seven universes per controller needs a real WLAN frame-rate/jitter test before claiming installation performance.

## Original Schéma evidence and receiver references

Reviewed original repository `scnq-schema` revision `f0ff60db9e43c8e88e3af299ff850149a1ccbeda`:

- `Main/vl/Plugins/ArtNetOutput/Schema.Plugins.ArtNetOutput.vl`, `ArtNetMultiUniverse`, contains 510 and an explicit RGB-padding comment. Its exported `Main/Exports/src/Schema.Plugins.ArtNetOutput.vl/Schema.Plugins.ArtNetOutput.vl.1.cs`, `ArtNetMultiUniverse_P.Update` (line847), computes ceil(stream length/510), slices each chunk and adds the chunk index to the starting universe. Constants at lines979/991 confirm capacity/comment. `ArtNetMultiUniverseWithOffsets` uses512 and still contains TODO annotations in VL, so exact parity with that alternative is not asserted.
- `Main/Exports/src/Schema.Plugins.DMXOutput.vl/Schema.Plugins.DMXOutput.vl.1.cs`, `DMXOutput_C.Update` (line110), allocates a flat buffer using512 times UniverseCount, maps pixel/model bytes at Setup.Channel and tracks usage. Its old strict boundary guard is not copied into Rust's one-based API.
- `Main/Exports/src/VVVV.Schema.Core.vl/VVVV.Schema.Core.vl.2.cs`, `FilterFixturesByOutput` (line669), filters fixtures by named Setup.Output before output dispatch. Rust uses the same separation between logical fixtures and named network destinations with independent capture buffers.

[WLED Art-Net documentation](https://kno.wled.ge/interfaces/e1.31-dmx/) describes RGB packing, network mode and performance recommendations. [WLED receiver source](https://github.com/wled/WLED/blob/main/wled00/e131.cpp), reviewed 2026-11-28, defines170 RGB/128 RGBW pixels per universe and handles the first-universe start address separately from subsequent universes. These sources establish the intended mapping, while the tests establish software behavior in this port.

Regression coverage is in `tests/artnet_routing.rs`, `tests/output-ui.test.cjs` and the isolated `tests/artnet_routing_smoke.py` / `tests/artnet-routing-browser.cjs` flow. Only loopback sockets are used by transport tests.
