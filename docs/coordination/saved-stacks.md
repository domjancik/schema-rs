# Saved Stacks

## Typed parameter controls · dd7d5a9

Verified on Temple Preview and production, commit dd7d5a9234aef324f2befb329d7b74ad45863e65, artifact 3400a1a7737b. Both public checks exercised the actual five-light toggle in Stagehand, Inspector and Surface with scripted provider replies. The extra Surface and undo assertions were added to the browser test after packaging. No real prompts or hardware were used. Passed 698 Studio tests (six ignored), 80 portable engine tests, 93 cloud tests and 40 Chrome journeys. Formatting and portable strict Clippy passed. Full Clippy stops on the existing schema-audio type complexity lint.

Studio, Surface and Stagehand choose editors from public parameter descriptors. Floats and integers use sliders, a Boolean uses a toggle, an enum presents its declared choices, and a color opens a picker. Two named numeric states remain a separate option for an existing numeric selector. A Boolean stores JSON true or false. It never needs numeric states.

For a single toggle on five linked lights, expose `Dim by incoming value` on one Create.Color with a Create.Value input of 0.1. Use `saved.share` with the source first and all five destinations, then `surface.shared` with only the exposed source reference and no states. The switch reads the definition value even when its source has a local override. Each draft rechecks all affected owners. In capture mode the lights show 100% when off and 10% when on. Without the incoming value both states give full color.

The planner advertises typed controls via `typedSurface:1`. Existing numeric controls stay compatible. Mixed explicit groups require matching kinds and enum options. Read-only, stale and incompatible targets fail as a unit. Use the integrated Surface for typed edits. The separate remote player does not offer these typed controls.

## Stack Reference editing · 7fe1d69

Temple Preview and production verified on 7fe1d693d425858ead4f52d095332e09fb57738f, artifact a7f732a3da3b. Both public Chrome runs exercised the linked palette and direct definition edits. Cold WASM transfers took several minutes on the verification connection. Local checks passed for 695 Studio tests (six ignored), 78 portable engine tests, 92 cloud tests and 25 Stagehand Chrome journeys. Portable strict Clippy passed. Workspace strict Clippy remains blocked by schema-audio type complexity.

In Stack, open Saved, select a definition and use **Insert Stack Reference** on a layer or branch. The linked root shows its name and use count. Select it or a descendant and choose **Edit definition** in Inspector. Changes now publish to all clean uses. Drag an exposed control for a live preview. Release to commit one edit. Done leaves the shared editing mode. The reference menu also offers local overrides, reset and Make unique. Resolve diverged links before entering definition mode.

Studio represents the reference as a saved link at the graph root. Each light still evaluates a native graph with its own inputs and clock. Keep fixture-specific transforms outside a shared branch or use explicit overrides. A Fixture Reference remains a separate input.

Stagehand should inspect the library before duplicating behavior. The preferred sequence for a new palette is to build one selector, expose its numeric Fader, use `saved.share` with the source first and four destinations, then `surface.shared` targeting the single exposed source field. A binding stores the definition ID, relative path, property and source parameter. A new link inherits changes. If the source is detached or the binding changes, recreate the control. Use `saved.set` to change one field for all uses and `saved.override` for exceptions. Stagehand must have edit access to every affected owner, including new uses. A local exception keeps its value.

Regression coverage includes a five-light Warm/Red proposal, sixth link, scoped denial, driver edits, publication of exposed fields, independent positions, undo, and the Inspector drag before release. Browser journeys use a simulated model response through the hosted planner and Studio in capture mode.

Released 2027-01-01. Baseline b3faf9e. Previous public build 00e9968.

## Shared design for R1–R4

The engine owns a project library of named graph definitions and their linked uses. A copy is an independent graph snapshot, like a Play Gift. A linked use runs an ordinary native graph in the destination fixture context. Materialize it on write so clocks, memory, random state, drivers and per-fixture inputs remain independent. One authored update fans out to the linked uses inside a single Studio transaction. No runtime performance gain is assumed. A fixture reference still names another fixture and never implies a shared graph.

Save captures a layer, branch or driver. Copy and Link place it. Make unique removes the association and keeps the evaluated graph structure. Update republishes the selected source to linked destinations. Explicit overrides are local and resettable. Fail safely when another linked branch has diverged. Consolidation compares structure and lifts compatible property differences into overrides. Avoid name-based matching, hidden fixture retargeting and changes to patching or output.

The Studio adapter supplies the same catalog and edits to Library and Stagehand. All targets use fixture IDs, zero-based layers and optional node IDs. Paths are relative to the definition root. Review the actual affected owners, including linked uses, before editing. An edit confined to selected lights must never mutate other lights transitively. Stagehand can propose project changes only. Personal storage and file transfers require explicit local user actions.

## Work and acceptance

| Milestone | Owners | Acceptance |
| --- | --- | --- |
| R1 capture | Rework, Studio | Name a branch, insert it elsewhere, independently edit the copy and undo. |
| R2 links | Rework, Studio | Change a shared source once across multiple lights. Detach one, repeat, reopen the project and undo. |
| R3 parameters | Rework, Studio | Override and reset local values including fixture selectors. Preserve binding identities. |
| R4 discovery | Interaction | Inspect, save and reuse via Studio commands. Deny a global update when only four of twenty owners are authorized. |
| R5 portability | Temple, Studio | Keep project definitions in the bundle. Recover recently applied stacks locally, explicitly keep a personal copy, export and reimport a definition without chat or project metadata. |
| R6 consolidation | Rework, Studio, Interaction | Combine matching graphs including compatible differences, preserve original appearance and reject incompatible structures atomically. |

## Using the release

Open the bookmark in Stack or Block Library. Save layer or Save branch captures an independent definition. Choose a definition to place a copy or a link. Review the destination before replacing the graph. Saving the original alone does not link it. Edit a linked graph and review the shared update to publish it. Use local overrides for intentional differences. A separately modified destination blocks publication until resolved. Make unique keeps its current graph.

Select several fixtures and consolidate their corresponding layers, or use Link matching layers when Studio finds compatible unlinked layers of the same fixture model at the current index. Review the list, then name the new shared stack. Existing differences become local overrides. The engine rechecks compatibility at commit.

The Personal, recent and import menu restores a snapshot into this project. Recent contains up to 16 successfully captured applied Stagehand layer results in this session. Personal is explicit device and browser storage. Export transfers a definition without external files, the rest of the project or chat. Check asset and fixture dependencies in a destination project. Stagehand sees project definitions only. Planner layers are one-based and converted at the Studio boundary. The current Stagehand workflow supports layers 1–3.

## Release evidence

Both [Preview](https://schema-temple-builder-studio-preview.vercel.app/) and [production](https://schema-temple-builder.vercel.app/) served 83672124d299a43283922cb40f869e42b41e978b, artifact 4cb4f88f8e6e. Engine f4b114a and a1a9353, Studio adapter 28cb9ad, planner 2d1bfe7, UI b17035d, matching a5fe8f7 and 8367212. Main 845797e included.

Verified 686 Studio tests with six ignored, 85 engine library tests, seven fixture reference tests, 89 cloud checks and 26 packaged Chrome checks. Public aliases each passed isolated transfer, Stagehand reuse and phone sheet journeys. Additional Chrome touch exercise linked nine independent copies on a 390 × 844 viewport in one history step. Twenty-fixture native tests covered per-instance differences, selected-owner scope denial, update and undo. Provider replies were synthetic. No physical handset, private data replay or hardware output. Studio formatting and web script syntax passed. Workspace Clippy with warnings denied stops on the existing schema-audio type complexity diagnostic.
