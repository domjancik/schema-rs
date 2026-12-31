# Saved Stacks

Baseline b3faf9e. Previous public build 00e9968. Work in progress, 2027-01-01.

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

Temple integrates and releases. Record test evidence and public SHAs here. Use capture-only projects and simulated provider responses.
