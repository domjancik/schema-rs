# Stagehand in the workspace

## Shared controls and live previews · 2027-01-01

Temple Preview and production run `cfe444b8174d` (artifact `15cf8b54d518`). Browser regression correction `a4d92ff` only changes test input.

- Use `surface.shared` for one inline and Surface control across 1–64 writable numeric targets. Resolve each fixture, layer, node and property within scope. Match type, unit, range and curve. Two labeled numeric states make a switch. A palette switch needs matching selectors in the stacks. The labels alone do not define colors.
- Sample control motion during the gesture. Use the approved draft fixture list for Stage rendering, including shadows, and resolve capture by fixture ID. Original restores the committed view. Apply writes one undoable change.
- To clear a scene, address fixture-linked nodes through their fixtures exactly once. Remove independent objects separately. Check virtual dependencies before removal. Zero fixtures is valid.
- 691 Studio, 85 engine and 91 cloud tests passed. Six Studio tests ignored. All 24 Stagehand Chrome checks passed across the suite and corrected single rerun. Both public aliases passed the five-light drag, empty scene, undo and four-light aiming journeys with scripted planner replies and disposable projects. No hardware or live AI exercised.

Baseline ea68064. The deployed fallback at kickoff is 67fd19a. This plan extends [shared commands](shared-studio-commands.md). The same Studio document, conversation and pending proposal serve every entry point. Selection refers to stable owner IDs. Access remains scoped and the hosted recording notice precedes transmission.

| Milestone | Owner | Acceptance |
| --- | --- | --- |
| M1 | Clean-room Studio and Temple | Phone Peek, Split and Expanded sheet, direct navigation, growing composer above controls, keyboard and safe area handling, no routine invite or quota text. Access sheet, contextual recovery and first-send consent. |
| M2 | Stagehand Interaction and Temple | Carry removable selection, panel and parameter context into one composer. Refine a four-light edit from Stage, Stack, Inspector and Surface. |
| M3 | Rework and Temple | Shared revision-checked editable preview, per-panel annotations, additions and removals, before/after, Compare, Discard, Apply and one undo. |
| M4 | Stagehand Interaction and Studio | Multiple playable controls, pin, reorder, collapse, dismiss, navigate and promote stable references to Surface. |
| M5 | Temple and Rework | Spatial direction, angle, range, path and geometry handles, native graph and timeline editing within a proposal. |
| M6 | All teams | Desktop, tablet, small phone, touch arbitration, keyboard, reduced motion, accessible alternatives, performance, persistence and recovery. |

## Integration

Use isolated commits and a single Temple release owner. Verify main before each integration and release. Run Rust, cloud and capture-only browser tests. Verify the exact version on Preview before production. Test real provider selection separately from scripted proposals. Never include credentials or private conversations in receipts. Track limitations per milestone.

The mobile sheet belongs to transient Phone layout. Its position never changes project history or desktop docking. Resize by dragging the separator or tapping to cycle. Keep a reachable composer when the viewport shrinks. The Stagehand navigation item returns to the originating workspace.

## Release record · 2026-12-31

First Preview 0eca970 was checked on the public alias. Integrated release 00e99682fe4d (artifact 3d6cfde4bb50) then passed public checks on [Preview](https://schema-temple-builder-studio-preview.vercel.app/) and [production](https://schema-temple-builder.vercel.app/). Both use the same Temple package with main 845797e included.

| Milestone | Shipped behavior and test coverage |
| --- | --- |
| M1 | Stagehand in phone navigation, resizable sheet and composer, invite access in Settings. Tap cycling, viewport resize, access and return without history changes tested. |
| M2 | Close the desktop dock to reveal panel header shortcuts. Open the floating composer from Stage, Stack, Inspector or Event input. Removable context hints preserve edit permissions. |
| M3 | Shared draft with original/preview comparison and Apply or Discard. Gesture revisions reject stale edits. Overlay comparison and discard preserve history. Applied group controls and edits undo in one step. |
| M4 | Control cards support pinning, reordering, collapsing, dismissal and explicit Surface promotion. Public scripted journeys covered Look capture, slider refinement, promotion and undo. |
| M5 | Stage markers, beam and range gestures, path handles, draft stack and Inspector changes and continuous Timeline lanes. Unsupported dynamic position drivers remain read-only. Graph reconnection is limited to compatible branches in the same layer. Local tempo follow-ups retain the edited mapped radius. |
| M6 | 664 native tests passed, six ignored. 86 cloud tests, 21 Stagehand workspace cases, panel captures and an additional desktop overlay case passed. Chrome touch emulation covered 320, 390 and 768 pixel widths, reduced viewport height and reduced motion. Overlay sample recorded 94 frames in 1.2 seconds on the local desktop GPU. This measures continued rendering only. |

Public checks used fresh browser contexts and synthetic replies. No private replay, live model evaluation, physical handset, assistive technology certification or hardware output was involved. Repeat with real handset keyboards and mobile GPUs for device-specific performance data. The overlay regression was added against the packaged release after publication, with no runtime changes.
