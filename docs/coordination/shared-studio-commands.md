# Shared Studio commands

Temple integration at 67fd19a, following the first release at 40fefdf. The shared [catalogue](../../apps/studio/release/cloud/commands.json) is compiled into Studio and packaged beside the hosted planner. Only clients advertising studioCommands version 1 receive these proposals. The model sends typed studio actions, never arbitrary palette strings. Existing graph and scene operations remain compatible.

## Ownership and extension

- Stagehand Interaction maintains conversational discovery and the controls. Add the descriptor, supported fields, scope, and any slash alias together. The planner checks the descriptor and target scope. Rust resolves references against the current draft and audits the resulting changes.
- Rework maintains the underlying project and Show operations. Capture includes layers and controls. The project master remains independent during Look recall. A named group controls physical layer one and preserves other layers. Reusing a name with different targets fails.
- Studio maintains the presentation. A command can present a control without requiring a change first. Scope changes invalidate pending edits. A slider updates the preview on release. Apply commits once. Use the card selectors to navigate between controls without replaying their actions.
- Temple Builder packages the catalogue and verifies the recording notice, invite checks, and deployment hashes. Keep diagnostics private.

## Regression

The integrated changes include Interaction dd2819b, Rework 34cb694 and clean-room 3418f50. Review targets are separate from writable owners and still require user approval. Each generated tab validates its own targets. Repeating an identical request should open the existing controls without another edit.

From Surface choose Master and group brightness on an empty panel or use the plus menu on an existing tab. This creates a tab for the current groups and master. Group references resolve by stable Show ID. A renamed group stays bound. These local sliders do not grant remote write access.

Use the recorded brightness request after a Look capture and underwater change. Expect one project master, never a Dim wrapper per light. The [browser journey](../../apps/studio/release/test-shared-commands.cjs) uses a deterministic model response, real planner and real WASM. It verifies the following turn sees the dragged value, and undo restores the original master. Native tests cover Look persistence, permission changes, graph preservation and group isolation with 18 of 19 lights. This does not measure live model command choice.

Run cargo test --locked --lib from apps/studio, node --test release/cloud/*.test.cjs and the shared commands case in release/workspace.test.cjs with STUDIO_TEST_SITE pointing at the packaged Temple site. For standard Studio the same test runs without a hosted recording notice.
