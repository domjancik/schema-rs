# Shared spatial systems

Fire and Sparks are native Rust blocks shared by native hosts and the browser/WASM engine. A “world” is an ordinary fixture hosting system blocks in its normal layer stack. There is no separate world document, editor or resource registry.

Load [the output-disabled example](../examples/shared-spatial/mapped-fire-sparks.project.json) through Projects → Import. Road systems hosts Fire and Sparks. Campfire carries a normal position animation plus typed emitters. Three rings sample the systems and add their color banks. Empty-pixel fixtures host control logic without reserving DMX channels; fixtures can also combine systems, emitters and physical pixels.

## Blocks

| Block | Purpose |
|---|---|
| `Spatial.System.Fire` | One heat value per mapped pixel, cached distance graph, upward-biased heat transport, cooling and local fuel injection. |
| `Spatial.System.Sparks` | Bounded particles in continuous scene space; wind, gravity and optional mapped-pixel heat buoyancy. |
| `Spatial.Emit.Fuel` | A typed spherical fuel contribution at incoming Position or evaluated fixture Position. |
| `Spatial.Emit.Sparks` | Typed particle births with rate, radius, velocity and lifetime. |
| `Spatial.Sample.Fire` | The referenced Fire system’s colors at this fixture’s mapped LEDs. |
| `Spatial.Sample.Sparks` | Particle contributions sampled at actual mapped LED positions. |

A system reference is the exact runtime node path `fixture-id/layer-index/node-id`, for example `road/0/2`. Host fixture, layer and node distinguish multiple same-type systems. Studio offers World fixture and System block selectors, Open host stack, and creation of a new ordinary host fixture. schémaboy offers typed reference selectors and emitter checkboxes. No reference requires a fixture name match.

## Connecting sources

1. Add a Fuel or Spark emitter to an ordinary fixture. Use normal Position blocks/animation to place it.
2. Set its System to a compatible system block. Each emitter and sampler has its own assignment.
3. In that system’s inspector, check the emitter under Fuel/Spark emitter inputs. Its stack card shows an input count and shortcut. Assigning a source does not silently connect it in Selected mode.
4. Select one emitter for a pair or several to combine sources. All matching emitters mode accepts current and newly assigned sources of the compatible type.

The `Emitters` property is an ordered JSON/ScenicScript sequence of block-reference strings, not a position or general-purpose emitter object. Fuel and particle-birth controls belong to separate typed nodes. Typed contributions travel in ordinary result banks, so normal gates, merges and recorded/held banks govern their flow. The bounded scheduler consumes the resulting layer banks; it introduces no authored spatial-zone entity.

To couple systems, select a Fire block in the Spark system’s Heat system selector. Choose Unassigned to disable buoyancy input. Fire systems update before Spark systems. Other dependency types, recursive system feedback and fluid simulation are not implemented.

## Geometry and simulation

- Coordinates use existing Schéma XYZ metres, Y up. Local pixel positions rotate X, then Y, then Z in turns and translate by the fixture’s evaluated Position. Input-host pixel maps and evaluated pixel-position banks are respected.
- Fire’s domain is the union of physical pixels assigned to that Fire block by sample references, including temporarily bypassed samples or muted sampling layers. Several samples of one fixture share its physical heat values; they do not multiply the simulation. Gain/dimming/composition remain local to each sampler.
- Cached neighbors are up to 24 nearest LEDs within Neighbor distance, weighted by distance and an upward transport bias. Heat transport uses the weighted physical neighbor spacing (minimum 2 cm), not the search radius; default Transport is 0.9. The spacing is cached with the graph. Fuel contributes a small steady amount plus stochastic bursts; local weight and Rate scale their amplitude rather than the burst probability. Physical proximity can couple different fixtures or strip faces. Larger gaps remain disconnected. A spatial hash accelerates lookup only; no heat is stored in grid cells or empty space.
- Geometry edits rebuild links while retaining heat by fixture/pixel identity. Emitter-only motion does not rebuild the graph. Moving a system host’s marker does not transform its consumers: all systems currently use common scene coordinates.
- Sparks move freely through space, including gaps with no LEDs. Sampling measures distance to particles; it does not constrain them to a pixel graph. Heat influence reads nearby mapped-pixel heat, without creating a heat volume.
- System/emitter declarations use the existing cloned-state probe, sharing it with light-emitter discovery. Actual system state advances once per fixed 1/30-second step. Samplers only read prepared output banks. The existing owner-before-driver latch timing applies to driven numeric properties. References and emitter lists remain authored selections.
- The engine clock drives simulation. Changing Seed re-seeds future stochastic updates while retaining existing heat/particles. Pausing freezes it. System Enabled, bypass and host-layer mute control scheduling; ordinary gates control carried emitter banks, not system resource declarations. Disabled/bypassed systems freeze without catching up across the disabled interval. The host bounds catch-up to eight steps and a 0.25-second delta.

Fire is a geometry-aware visual heat model, not a physical fluid solver. Radius, transport and cooling require artistic tuning for pixel spacing. Neither WLED firmware fidelity nor real fixture brightness parity is claimed.

## State, history and saves

Runtime lives on the system node, alongside existing node state. Session checkpoints serialize heat identities, RNG, particles, fixed-step remainder and timing; geometry caches are rebuilt on restore. Old sessions without spatial state fields still load. Project/layout/content/bundle files store ordinary fixture stacks and references, rather than embedding a running simulation.

Property and connection edits use revision-checked engine commands and normal Undo. Undo changes authored data; it does not rewind live simulation time. Deleting a referenced system or emitter clears affected references/selections in the same transaction, preventing later node-ID reuse from reconnecting it. Undo restores that authored connection. A deleted and restored system starts fresh because ordinary authored history does not retain its removed runtime. Moving a referenced block within its fixture/layer preserves the reference; transferring it to another fixture/layer detaches its old references and requires reassignment.

Files using these blocks or zero-pixel control fixtures require an updated engine. No changes to the project/session version envelope are needed: stacks use existing properties and optional node runtime uses a serde default. Existing scenes with physical pixels retain their previous layout, content and output encoding.

## Bounded work and practical limits

- At most 64 authored systems, 256 emitters, 2,048 samplers.
- At most 32,768 total Fire-domain pixels and 65,536 sampler pixel reads per frame.
- Up to 24 neighbors per pixel and 512 particles per Spark system.
- Graph construction aborts with a diagnostic after eight million candidate visits. Dense/coincident maps may need a smaller radius or split systems.
- Missing/incompatible references produce diagnostics and black sample banks. Explicitly unassigned blocks remain inactive. An over-budget system does not become an implicit volume or a pass-through effect.

These are safety bounds, not refresh-rate guarantees. The independent sphere/Kfir prototype timings exclude full engine/probe/snapshot overhead. Measure actual scene load on the target device; no Orange Pi hardware performance or activation is claimed by this change.

For isolated full-engine CPU timing: `cargo run --release --no-default-features --example spatial_bench -- examples/shared-spatial/mapped-fire-sparks.project.json`. This never opens an output transport.
