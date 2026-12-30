# Stagehand graph editing

Open a lighting project in capture, select Entire scene, and send “Add animation from black using trigger with hold and attack decay” in Local recipes. The first layer on each physical fixture gets a Dim wrapper with Trigger → Hold → Attack/Decay on its Value driver. Empty first layers get a warm constant as well. Existing darkness stays dark. The other layers keep contributing, so the whole output may not go black. Switch to Selected to limit the same recipe to the current light selection. Compare, Apply, then use one Studio undo.

## Refining a managed effect

After applying a pulse, type “Make it slower”. Studio verifies the managed branch against its recipe before editing. If the behaviors, ordered children and named drivers still match, each block keeps its original ID. The pulse clock changes from 3 to 4.5 seconds. This lets a project with unavailable extensions keep references to any of those blocks. A structural replacement still allocates fresh descendant IDs and can be refused when unknown files may reference the old blocks. A manually edited branch still needs review.

Run `node --test --test-name-pattern=Unknown release/workspace.test.cjs` in Studio against a packaged site. The test imports a protected record, checks a destructive edit is refused, then compares the complete stacks before refinement, after Apply and after Undo.

## Hosted proposals

The client supplies a lighting block catalog from the same engine as Studio. The service exposes it through the catalog inspection workflow alongside exact stack inspections. No provider-supplied UI commands run. The field lightingTargets gives writable physical fixture IDs. The focus and selection appear separately. A single action can address many lights only when every addressed block has the exact inspected node ID and behavior.

Each action uses op `block`, ids and layer 1–3. Except for createTree, include node and behavior. Trees use behavior, optional properties, ordered inputs and drivers keyed by property. Each input and driver is another tree. New trees are capped at 128 blocks and 20 levels. New IDs come from Studio.

| Action | Effect |
| --- | --- |
| createTree | Install tree on an empty layer |
| insertTree | Insert tree at a zero-based input index |
| wrapTree | Wrap the addressed branch with tree, inserting that branch at index, default 0 |
| replaceBehavior | Retain ID, compatible settings, inputs and drivers. Supply behavior and optional properties in tree |
| connect | Attach tree to property, or copy from an existing layer/node/behavior using from |
| disconnect | Restore property fallback or set value |
| copyTo, moveTo | Transfer an ordinary branch to toLayer. On populated destination provide destination with node and behavior and an input index |

To replace a driver, use a single `connect` with its inspected identifiers. The new tree gets fresh IDs while the owner's scalar range and per-axis mappings stay in place. Inspect `ranges` and `vectorRanges` on the owner, including reversed or fixed axes. Inspect the replacement before addressing it again. A separate `disconnect` explicitly removes the mapping.

Replacing or disconnecting a driver requires driver and driverBehavior for the current root. Disconnecting removes its mapping. A copy is independent. Engine validation, permission checks, candidate review and undo still cover the entire proposal. Typed lighting operations exclude scripting, system/file access, scene actions, protected routing and shared emitters. Spatial source creation and removal use the separate managed emitter operations. Creation properties are bounded numeric, boolean, RGB and short numeric vectors. Unsupported values and incompatible links reject the proposal.
