# ScenicScript compatibility

Integrated Studio supports typed Surface controls for writable Boolean, enum, color, float and integer parameters. Numeric named states are preserved. Use the project bundle to retain control bindings. The separate remote player does not edit the new typed Surface controls.

Stack Reference is an authoring link in the project bundle. The resolved native graph runs independently at each use. A plain ScenicScript export of one graph does not transfer project library links, local override metadata or shared Surface controls. Keep the bundle for round trips. See [Saved Stacks](coordination/saved-stacks.md).

## Studio workspace transition

Studio and the headless engine share fixture patch validation, channel allocation and repatch planning. A fixture with `output` set to `:none` must use universe 0 and address 1. Its model is validated and its stack is evaluated. Encoded preview bytes remain in process and never occupy default or named destination slots. An empty output string still means the default destination. Older engines reject the reserved name. Never replace it with an empty string during migration.

Map images and alignment are optional authoring data shared by the engine and Studio. Project and layout documents carry `map_images`. A project folder or portable archive declares `map_images: true` in `schema.json` and stores the three supported planes in `layouts/map-images.json` only when image data exists. Older folder readers reject the unfamiliar inventory. Files without images retain their prior format. Lighting-only export removes the images. Editable shares can include a floor plan, so remove sensitive images before sharing.

Studio and the CLI now depend on the same engine package. Desktop Studio enables `remote` and `output-drivers`. Browser Studio enables `browser`. Building a driver neither starts a sender nor arms output. Live trims are transient performance controls. Reopening a project restores the authored driver endpoints. During a Show fade, progress nodes have a `show/` prefix to distinguish them from the authored inspection tree.

## Engine behavior

This engine consumes the reference `name` / `stack` envelope, one public behavior key per block declaration, ordered `in` sequences and nested property-driver declarations. Repeated behavior names remain independent children. Import and export are supported for the declared catalogue; unknown behaviors/properties and malformed values are rejected. Optional original envelope metadata is currently accepted but not retained through export.

The selected source reference is `../scnq-schema/Main/Exports/src`, with contracts in `../scnq-schema/codex/blocks/records`. UI design reference: `../schema-stack-lab`, sibling chat “Analyze Schéma visual stacking and interactions.” No source application patches or sibling prototype files were modified.

## Documented native catalog

All 178 public identifiers have executable Rust implementations. See [catalog port](catalog-port.md) for module boundaries, typed banks, adapters, history behavior and known parity limits. The complete source inventory is [documented-catalog.json](documented-catalog.json); [port-coverage.json](port-coverage.json) distinguishes broad catalog checks from focused semantic evidence.

ScenicScript retains ordered children, separate numeric/boolean drivers, enum names or indices and typed XYZ literals. Nodes follow their source's merge/first-child/selection rules. Maps extrapolate, Steps rounds to Count - 1 intervals, and Crossfade accepts all eleven native shapes. Fixture pixel geometry and setup channel are explicit. Complex original .NET literals and arbitrary scalar spreads are not generalized by this importer.

## Rust extensions

| Key | Properties | Meaning |
|---|---|---|
| Spatial.Distance | Fixture, Position: [x,y,z], Auto/Setup | Fixture-target distance when selected or referenced; empty Fixture retains fixed-point behavior. |
| Spatial.Axis | Axis: 0/1/2, Minimum, Maximum | Clamped normalized fixture position along X/Y/Z. |
| Modify.Color.Dim | Value | Scale RGB from black (0) to the incoming color (1). Preserve alpha. |
| Modify.Look | Gain, Tint, Tint Mix, Saturation, X, Y, Z | Adjust existing Value, Colors and Position on one input bank. Supports a Colors driver for Tint and scalar drivers for the remaining controls. |
| Script.Value | Code | Bounded Rhai expression/program returning a scalar. |
| Script.Pixel | Code, Color | Bounded Rhai color source evaluated for each LED. Return scalar brightness using Color, or an array of three normalized RGB channels. pixel is the zero-based LED index. u spans 0 to 1 on each strip and is 0 on a one-LED fixture. The engine exposes t, s, x, y, z, index, count, and input. x/y/z describe the fixture position. |

These extension keys are not claims about native gamma registrations. Their programs require schema-rs or an extension implementation in another runtime. Most routine work should use native blocks. Use Script.Value for custom math, for example `input * (x + 5.0) / 10.0`; constants/index are exposed as floating-point values.

Drivers retain the inspected export's owner-before-driver timing; they do not use the sibling mock editor's immediate-driver evaluation. ScenicScript saves custom numeric and boolean driver endpoints under `driver ranges`. Property drivers read scalar values from their output banks. Vector literals for extensions use three-element numeric arrays; complex original typed .NET literal encodings are unsupported.

This is source-informed structural interoperability plus tested Rust behavior, not full Schéma runtime conformance. The repository tests establish explicit cases, including ordered children, typed parameters, driver delay, higher-layer input, map/dimmer-to-DMX output and state-edit history.

## WLED pixel effects

The separately distributed [WLED Effect plugin](wled-effects.md) supplies one Create.Color.Pixel.WLED block in native and browser engines. Its Rust renderer returns ordinary color banks that compose with Schéma palettes, drivers and layers. The catalogue and reference evidence are in the plugin package.

## Lighting and motion additions

See [lighting/motion contracts and examples](lighting-motion.md). Position/current/group and random public names are ported with explicit Rust timing/seed behavior; audio modulation uses the native AudioLerp formula with host audio context. Light.Emitter, Light.Receiver, Create.Position.Random and both Bézier nodes are native Rust extensions. Analytic 3D light fields are not physical photometry or rendered fog. Random/tween dependency equivalence has not been measured against native Schéma.

## Component packages

[Component plugins](plugins.md) add engine-scoped `Plugin.<id>.<name>` nodes implemented by native graphs and bounded static Rhai scripts. They require schema-rs and its loaded package registry. This is not a native gamma plugin ABI or binary dynamic loader. Unloaded definitions remain available for scenes, serialization and history, while execution returns no output with a diagnostic. Structural transitions/memorize inside templates, partial vector bindings, and dynamic script source parameters are rejected.

Modify.Repeat preserves source-derived frame playback modes, duplicated bank capture and the 402-sample recording guard. The guard is a serialized runtime latch instead of an evaluation-time authored Record mutation; toggle Record off then on to re-arm it. See [the Repeat contract](lighting-motion.md#recorded-repeat).


Windows and macOS Open DMX USB output use optional FTDI D2XX libraries; Art-Net remains platform-independent. One selected universe/device, no USB input/RDM or simultaneous transports. Linux excludes the D2XX loaders and continues using Art-Net/OLA. macOS uses Application Support and an optional native menu-bar launcher; real Mac execution/USB validation remains pending. See [macOS support and release limits](macos.md). See [Open DMX on Windows](open-dmx-windows.md).


## Browser host

The optional WASM browser host uses the same evaluator, ScenicScript parser, native blocks, bounded Rhai scripting, command validation and undo/session schema. It supports Studio/schémaboy editing and snapshot subscribers for web animation. Browser storage replaces native project folders; physical transports, native file watches and folder-based component loading are unavailable. Existing session-embedded component definitions evaluate normally. The scene schema still uses fixture IDs/banks; its outputs can drive non-lighting consumers without an Art-Net adapter. Browser lifecycle scheduling does not provide unattended lighting guarantees. See [browser host and embedding](browser.md).


## Saved host selection

The client supports saved HTTP(S) host origins, direct Studio/schémaboy links and QR generation/reading. Opening a host uses its own UI and login in a separate browser/app window. There is no remote engine adapter or native/browser network discovery in this addition. Saved hosts are scoped to the app origin/profile; credentials are excluded. Camera QR input requires a secure context; image/manual pairing is available without camera access. App reload/update preserves the browser session and history; native engine upgrades remain a host operation. See [servers.md](servers.md).

## Authoring state additions

Nodes optionally carry `bypassed: true`, also preserved in ScenicScript. Sessions optionally include named authored checkpoints and embedded portable resources. These fields are omitted when empty/default. Older engines reject projects/sessions that use these additions; update the target engine before transferring them. A rollback must retain the compatible engine if the older binary cannot validate its saved session. Portable bundles use their own versioned format and are imported through the project API rather than decoded as ordinary projects. See [authoring tools](authoring.md).


Saved formats use shared [versioned storage migrations](storage-migrations.md). Version 1 projects, sessions and bundles remain readable; first replacement preserves their originals. New saves use version 2, including every retained undo/redo project.

Fixture `marker_color` is optional layout metadata (`#RRGGBB`, absent/null means unmarked). It participates in native edits/history and project/session/bundle storage, but never automatically contributes to evaluated light banks, DMX or preview lighting. Existing files without it load unchanged; transferring marked fixtures to an older engine requires updating that engine first.

DMX slot source `lightness` is the per-pixel HSL color lightness source. Existing models and sources retain their behavior; older engines must be updated before loading a model that uses this new source. It is supported by both native and WASM encoding, including serialized projects, sessions and undo history.


## Explicit driver endpoints

Optional owner `driver_ranges` metadata and ScenicScript `driver ranges` map scalar driver input0–1 to saved destination endpoints before typed conversion. Missing metadata retains legacy behavior and the existing owner-before-driver timing. Replacing a driver preserves endpoints; clearing it removes metadata and uses the stored property literal. This is additive version2 data and requires an updated engine for files containing the new field. See [saved driver endpoints](driver-ranges.md).

## Fixture-hosted shared spatial systems

Native Rust `Spatial.System.Fire` / `Spatial.System.Sparks`, typed `Spatial.Emit.Fuel` / `Spatial.Emit.Sparks`, and `Spatial.Sample.Fire` / `Spatial.Sample.Sparks` run in both native and browser hosts. Systems are ordinary fixture nodes, not a new world resource. Fire is a distance graph over mapped LEDs; Sparks are continuous spatial particles. Exact fixture/layer/node references, selected/all-compatible emitter filtering, session continuation and zero-pixel control fixtures are supported. See [shared spatial systems](shared-spatial-systems.md) for evaluation ordering, simulation limits, authored Undo versus runtime and unsupported dependency types. This is an additive native extension; files containing the blocks or zero-pixel fixtures require an updated engine.

Distance.Plane samples the target fixture's same-frame evaluated Rotation, with setup Rotation fallback. Axis selects X/Y/Z in that inverse-rotated coordinate system; the default remains Y. Radius, Direction and Target/Local keep their existing semantics. Cross-fixture feedback is not iterated.

Mapped fixtures are no longer restricted to 512 pixels. A single ordered RGB fixture may span universes using the selected 510/512-slot packing. The existing total authored DMX footprint budget remains 262,144 channels; intermediate pixel banks and generated/host maps use a 262,144-pixel safety budget. Project/session/bundle validation, saved color banks, blending, scripts, setup generation and native encoding share this allowance. Art-Net packets remain at most 512 channels. Pixel plugin message/state byte budgets, shared Fire's 32,768-pixel domain, the 65,536 shared-sampler/3D-preview budgets and script execution budgets remain independent limits; this change does not promise arbitrary-size effects at real-time frame rates.

Schéma writes the canonical creator keys `Create.Color`, `Create.Value`, `Create.Position` and `Create.Color.Grayscale`. Importing legacy ScenicScript or serialized nodes normalizes the previous names, including children and property drivers. Re-export writes the current keys.

Combine.Merge replaces the Tool.Merge key on import and export, with the same ordered channel overwrite behavior. The two retired Index tools retain their original behavior and keys in imported stacks and sessions, including counter state. They are not listed for new authoring.

`Setup.Pixels.Circle` uses Radius in metres and generates fixture-local X/Z offsets. The fixture transform places and rotates the circle in the scene. Re-evaluating an existing Circle block regenerates its map with these corrected semantics. Saved pixel maps without an active Circle block retain their authored coordinates.

## Local instrument bindings experiment

[Phase 2](instruments/p2.md) adds versioned project assignments and the experimental Create.Value.Parameter source. Older readers may reject that block. A stack export does not carry project assignments. Existing indexed sources still read the same live events. The synthetic MPD218 and historical LPD8 regression data establish no physical device compatibility.

## Integrated Studio preview

See the [pilot limits](coordination/README.md). Scene nodes and namespaced extension records are optional. Use this engine revision or newer for editing these projects. Older tools may discard unfamiliar fields. Capture does not enable hardware output.

## Studio Stagehand interaction

The [Studio interaction guide](../apps/studio/STAGEHAND.md) describes the local command registry, configuration and sampling limits. Session pins, parameter recipes, capture buffers and trace links are transient. Exposed parameters and approved generated tabs use the current instrument and Surface formats. The Stagehand conversation extension remains v1. Offline images approximate the engine snapshot on static geometry and exclude live inputs, shadows and post-patch device behavior. Older planners can continue using single responses. Discovery and bounded repair require compatible planner code. No remote model can apply edits or navigate the editor.
