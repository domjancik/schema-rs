# Stagehand handoff

Stagehand runs inside Studio on native and WASM. The `schema.stagehand` panel in `apps/studio/src/stagehand.rs` and its submodules uses Studio's current document, selection, capture playback and undo history. Local recipes work offline. AI proposes the same typed actions through `POST /api/stagehand`. Rust validates both paths.

## Editing

- With Entire scene active, “Make only these lights blue” and “Pulse the selected fixtures amber” use the current fixture selection for that recipe. The panel scope stays unchanged. Local recipes reject unknown targets and negations. Select named lights in Studio first. Changing a shared emitter’s speed requires Entire scene.
- Start in local capture. Choose Lighting for stacks, Emitters for virtual sources, Lights for physical fixtures and Scene for geometry. Selected limits all downstream changes, including reparented children and disconnected receivers. Creating objects requires Entire scene.
- A request produces a disposable candidate. Refine a draft in place, compare Preview and Original, review affected objects, then Apply for one Studio history entry. A project change invalidates a draft. Output, remote preview and locked Perform block editing.
- Blue wash uses `tint` after the layer-one mix. A saturation-zero mask retains HSV brightness, then a multiply block applies the color. Existing driver trees and remaining layers survive. An explicit base color request uses `color` instead. In Temple the active global branch can mask that constant. A tint cannot illuminate a black input.
- Growing sphere uses one virtual emitter with an animated Range. Deletion unwraps generated receivers and checks references. Custom routing, unsupported block types and manual changes to generated branches can require direct Studio editing.
- Applied edits save up to 100 conversation turns in `schema.stagehand`. Generated effect links use `schema.effects`. Both use scene extension schema 1. Review the Share panel's conversation option before distributing projects.

## Numeric drivers

The [driver preview](https://schema-temple-builder-studio-preview.vercel.app/?workspace=build&extensions=stagehand) supports offline block edits. In Afterglow, return from the Value driver to its Dim color owner. Use Local recipes and send these prompts in order to try one draft.

1. `Selected block detach Value driver` removes the existing driver tree from this one property and recovers its static fallback.
2. `Selected block animate Value 20% to 80% over 4s` attaches a repeating sine wave on this free property.
3. `Selected block range Value 25% to 75%` adjusts the endpoints without replacing the wave. Apply once and undo once to recover the original tree.

Use the range command alone to preserve an existing animation. Local prompts accept one-word property keys and decimal or percentage endpoints. Selected block always addresses a single active block. The separate Selected scope also limits which detailed stacks the client sends. Fixture summaries, scene context, named effects and recent conversation may still describe other parts of the project.

The hosted planner receives eligible numeric targets and explicit ranges during inspection. It can propose sine, sawtooth and triangle waves. Changing ranges and disconnecting drivers require the exact driver root ID and behavior. The Rust validator checks the target again on the candidate document. Routing, scripts and arbitrary command strings stay outside these operations.

## Invite service

Mount `apps/studio/release/cloud/access.cjs` with its sibling `stagehand.cjs` and private Vercel Blob. The existing invite rows use `invites/<token SHA-256>.bin`. The server requires `OPENAI_API_KEY` and configured `COMMANDER_ADMIN_CODE` in the environment. `STAGEHAND_MODEL` defaults to `gpt-6.3-astra`. Verify account access before a live test. The standalone Stagehand endpoint does not issue invites.

On the Temple site use **Stagehand → AI assistant → Invite…** or **Share → Create AI invite…**. A non-modal browser form submits the masked admin code directly to Studio’s administrator endpoint at `/api/invites` (`apps/studio/release/cloud/invites.cjs`). The default is 50 drafts for seven days. Unlimited drafts are optional. Adding project edit access requires an active owned edit link. That access can outlast the AI invite. The public preview disables invite administration.

Choose **Revoke an existing invite…**, paste a link from this site and enter the administrator code. Only the AI token and code are sent with the revoke action. The issuer expires the shared Classic and Studio quota record with a conditional write. New AI drafts are refused. Already authorized requests can finish. The project link is independent. To also withdraw write access, replace the edit link in Share. Revoking an invite does not require a configured OpenAI key.

WASM uses `temple.invite` from session storage. Native uses `STAGEHAND_URL` pointing to the trusted API endpoint and `STAGEHAND_INVITE`. Share links grant project access separately. Invite quotas are reserved before planning, including requests that later fail. Unlimited invites still expire.

AI sends the prompt, up to eight recent turns, object and fixture summaries, and filtered stack trees to the host. Only requested trees go to the provider during one optional inspection pass. The planner accepts up to 64 actions, with inspection limited to 24 layers and 48 nodes per submitted tree. Large projects can exceed request limits. The service has no edit authority or direct hardware control.

## Verification

Run `cargo test --locked -p atelier --lib precision_tests` on native Studio to compare an Inspector edit, a Stagehand proposal and an authenticated paired HTTP batch against the same two-box project. Each route changes exactly 18 existing red Color values to #366cff with the same engine diagnostics and one undo step. Only Stagehand stores an additional conversation record. The API test runs on an ephemeral loopback port with output disabled. It verifies 401 without a credential, one revision increment after pairing, 409 for a stale inverse and undo propagation to the paired client. This exercises the existing native controller endpoint. It does not grant cloud or AI access.

The Inspector and Stagehand resolve one editable base color per targeted light. A missing, ambiguous, driven or mismatched source cancels the batch. The Inspector uses the existing color audition and commit flow. Stagehand discards proposals when their scope changes and checks the project again before applying. Preview requires local capture.

The precision tests use 18 lights under two scene parents with Builder disabled. They compare the complete project across preview, apply, undo and bundle reopen. Lifecycle tests cover late responses and revoked permissions. Spatial tests cover removing muted sources and rejecting unsafe receiver changes.

- `cargo test -p atelier --lib stagehand::tests` checks Temple lamp banks, undo and redo, scope boundaries, parents, effect cleanup and recipe previews.
- `node --test apps/studio/release/cloud/access.test.cjs apps/studio/release/cloud/stagehand.test.cjs` checks quota concurrency, privacy, allowlisted actions, inspection and tint proposals. These tests use provider and storage doubles. Live API access and the deployed invite path require separate verification.

## Core hierarchy in Stagehand

Select a door and choose **Light pair**, or ask “Put two lights over this door” in Local recipes. “Add a door with two blue lights” creates the door as well. Each fixture starts unpatched and follows its parent. The pair sits 15% in from either end of the top span. Stagehand exposes `context.topSides` with Builder. Each `addLight` action accepts `topOf` and an optional `topSide` of `left` or `right`. Omit the side for center placement. Use `follow: true` for parenting. The browser test in `release/test-lit-door.cjs` checks separate fixture positions, portable parent links and one-step undo.

Try “Group selection” to create a group while preserving world positions, or “Add a door with a blue light” with Builder enabled. The second request creates an unpatched spotlight parented to the door. Both work offline. Review all requested permissions before applying. One Undo removes the whole edit.

Clients advertising `context.draftRefs` can declare a name with `as` on place or addLight and refer to it in later actions using `{"ref":"name"}`. Names expire with the proposal and never become project IDs. Duplicate declarations, forward references, removed targets, cycles or permission failures prevent the entire edit. Older clients still use a follow-up proposal. See `release/test-lit-door.cjs` for the browser approval, undo and portable export checks.

Open [Stagehand alone](https://schema-temple-builder-studio-preview.vercel.app/?workspace=build&extensions=stagehand). Enable **Scene** and **Lights** before starting a draft. With Entire scene active, choose **Add group**. Follow up with **Parent to Group 01** using the group name from the reply. Only the current selection is reparented. Original and Preview compare the complete change. Apply creates one Studio history entry. **Clear parent** detaches the selection without moving it in world space. Selected scope permits reparenting to existing groups but excludes group creation.

The provider request advertises `context.hierarchy` independently of `permissions.builder`. With Builder disabled the service exposes groups and linked fixtures only. Older clients still require Builder for Scene. Rust audits each step and the complete proposal, including world transforms of indirect descendants. Geometry, finish edits and placing a lamp on a module require Builder. Changing Builder availability cancels pending drafts and resets Scene consent.

## Discovering Studio workflows

The hosted planner receives an index in `availableWorkflows`. Lighting enables `blocks` and `drivers`. Lighting plus Emitters enables `spatial`. Scene offers `hierarchy` when the client implements core parenting or has Builder. A client without Builder can still work with groups and fixtures on a hierarchy-capable host.

Ask for help alone or combine it with the exact tree in the existing inspection round. For example, request `{"inspect":[{"workflow":"blocks","id":"wash-1","layer":1},{"workflow":"drivers"}],"actions":[],"reply":"Inspect the wash"}`. The service keeps the two-pass limit. Selection limits tree access. The client still sends scoped trees to the service up front. The model receives requested trees on the second pass.

For a long stack, add `"node":73` or `"behavior":"Create.Value.Trigger"` to a fixture and layer inspection. Exact matches include immediate input and driver connections in both directions. `matches` identifies the actual matches. Neighbors are context. A repeated long result can use `sameNodesAs` to refer to the first fixture and layer with identical inspected nodes. Always use the intended target's fixture ID for edits.

Studio supplies up to 256 nodes per layer. When the request would exceed 1,800,000 bytes, Studio tries smaller windows of 128, 64 and 48 nodes before declining. A shortened layer carries `truncated:true`. A filtered subset carries `partial:true`. Neither establishes that an unlisted block is absent. Selecting fewer fixtures can make room for deeper inspection. The 155,000-character model input budget and 24 inspection requests per draft still apply.

The command labels come from the current Studio catalog. They explain equivalent manual steps. No arbitrary command dispatch is available. The per-node `edits` map lists un-driven properties, numeric animation targets, exact driver identities for range changes and detach, and structural operations. Driver subtrees and receiver nodes omit structural actions. Compatibility with a proposed destination and validation of the resulting project still run in Rust.

For an existing additive mix, use `{"op":"block","action":"insertColor","ids":["wash-1"],"layer":1,"node":8,"behavior":"Combine.Add","index":1,"value":"#112233"}` only after inspecting that node. The index is zero-based. Use `edits.insertColor.maxIndex` to append. A new ID is assigned locally. Apply records the whole proposal once.

Run `node --test --test-name-pattern=workflows release/workspace.test.cjs` from a built Studio checkout. The browser test uses the actual WASM editor, intercepts the Stagehand request and calls the invite handler and host planner. An in-memory invite store and simulated provider verify that two planning passes use one draft. It requires no live credentials. Rust coverage lives in `src/stagehand/driver_tests.rs`.

## One-time review

Leave Lights switched off and choose **Add spotlight**. Stagehand shows the missing category and resolved changes. **Allow once** opens the preview. Compare with Original and choose Apply or Cancel. Neither choice changes the permission toggles. Keyboard focus defaults to Cancel on a request submitted from the composer. Tab reaches Allow once and approval moves focus to Original.

Rust collects missing categories during validation of a disposable candidate. The reviewed document cannot reach playback or Apply before approval. Changing scope, selection, extension availability or the project invalidates the request. An edit refining an approved proposal requires fresh approval for its inherited categories. Selected remains a hard boundary, so creation still requires Entire scene. An unavailable extension cannot be granted through this path.

Hosted clients advertise `context.allowOnce`. Older clients retain the instruction to request a permission toggle. The model can propose typed changes only. The local approval reuses the existing plan without spending a second draft. Submitting another AI message still makes a new request.

## Reviewing an applied edit

Questions asked during a preview receive a **Draft answer**. You can discuss the preview before committing it. Apply saves those answers with the accepted change. Cancel keeps the discussion visible in the current session but excludes it from subsequent AI requests and new project history. An ordinary answer outside a preview remains eligible for **With chat** backups even if you have not applied another edit. This does not change earlier shared versions or retract requests already sent to a provider.

Choose **View changes** below an applied response. The list shows the resolved objects, lamps and emitters at Apply time. Its short history reference matches the suffix of the local Undo entry. A sequence of refinements creates a single transaction. The final draft is marked Applied and its predecessors are marked Refined. Answers and discarded drafts have no transaction. Opening a change list does not select or modify anything.

New `schema.stagehand` messages can carry an optional `applied` record. It contains a transaction UUID, typed historical identifiers and labels, and an optional reference to the one managed effect changed in that step. These are historical records. Copying a project retains them when conversation is included, while duplicating an object does not remap a past edit. The full change list and transaction ID are left out of the AI history payload. Portable copies and shared projects without chat omit the Stagehand partition. An imported change list does not recreate a local undo stack.

The local **Slower** recipe and “make it faster” check the current draft first, then the most recent applied edit when there is no draft. A single changed cue is resolved against its name and fixture IDs. A spatial effect must still have the same source and receiver set. Current selection, permissions and existing driver protection still apply. With several effects and no unique reference, the recipe asks for clarification. Earlier projects remain readable without this field. Earlier Studio builds that strictly validate message fields may keep the new chat partition opaque.

Tests live in `src/stagehand/lifecycle_tests.rs`, `src/hierarchy/tests.rs`, `release/test-preview-isolation.cjs` and `release/test-portable.cjs`. The last test checks decoded archive objects for a transaction reference outside an opted-in conversation.

## Closing an invite

Switching off either Share or Stagehand closes their joint invite form. The browser clears the form, aborts outstanding history or issuance requests, and ignores late responses. Closing a form cannot revoke a link already issued by the server. The [lifecycle test](../../apps/studio/release/test-invite-lifecycle.cjs) switches the actual extension controls with a disposable input and simulated late response.

[Stagehand interaction roadmap and acceptance tests](stagehand-interaction.md)
