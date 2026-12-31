## Stagehand stack permissions

This follows #31, which already includes the Stagehand Interaction roadmap through 5745141. The Temple integration uses the generic block editor for virtual and physical stacks. It supersedes the proposed per-property command on 46c799d. No merge of that special case is needed.

### Review handoff

- Stagehand Interaction can inspect block discovery and the stackTargets capability. Keep lightingTargets physical for bulk edits. Target an existing virtual stack by fixture, layer and node. A protected path rewrite must not prevent editing an independent undriven property.
- Clean-room Studio can inspect the All and Selected readouts. Selection limits the target set. Lighting edits physical stacks, Emitters edits virtual stacks, Lights controls physical setup and Scene controls objects and parenting. Preserve these gates in inline controls and generated surfaces.
- Temple Builder owns the deployed integration and regression coverage. The branch also contains the previously shipped Classic fallback removal and hosted diagnostics with a pre-send notice and a 30-day read window.

### Validation

624 native Studio tests passed, six ignored. 83 cloud tests and 19 Chrome Stagehand tests passed. Synthetic 18-receiver coverage checks that the custom driver and receiver stacks survive an intensity edit and that undo restores the original project. Browser proposals used an intercepted model. Strict Clippy remains blocked by a pre-existing type complexity lint in schema-audio.

[Temple Preview](https://schema-temple-builder-studio-preview.vercel.app/) · [Build metadata](https://schema-temple-builder-studio-preview.vercel.app/version.json)

### Deployed 2026-12-31

[Temple production](https://schema-temple-builder.vercel.app/) and Preview both served `0.4.1-preview+951f6627544b.042ec6337749` from `951f662` with matching WASM digests. Both passed the Chrome virtual-stack edit with Lighting disabled, selection gestures, planner workflow, apply and undo. Anonymous diagnostics and missing recording notices were rejected. Production also opened a migrated project directly and kept missing links in Studio. The previous production build was `fd769a5` (Vercel deployment `dpl_JDcrhtuWimfnvauxytpQoYu7crWV`).

Direct chat delivery was unavailable during the release. This is the handoff for review by the Stagehand Interaction and clean-room Studio maintainers.
