# Stagehand handoff

Stagehand runs inside Studio on native and WASM. The `schema.stagehand` panel in `apps/studio/src/stagehand.rs` and its submodules uses Studio's current document, selection, capture playback and undo history. Local recipes work offline. AI proposes the same typed actions through `POST /api/stagehand`. Rust validates both paths.

## Editing

- Start in local capture. Choose Lighting for stacks, Emitters for virtual sources, Lights for physical fixtures and Scene for geometry. Selected limits all downstream changes, including reparented children and disconnected receivers. Creating objects requires Entire scene.
- A request produces a disposable candidate. Refine a draft in place, compare Preview and Original, review affected objects, then Apply for one Studio history entry. A project change invalidates a draft. Output, remote preview and locked Perform block editing.
- Blue wash uses `tint` after the layer-one mix. A saturation-zero mask retains HSV brightness, then a multiply block applies the color. Existing driver trees and remaining layers survive. An explicit base color request uses `color` instead. In Temple the active global branch can mask that constant. A tint cannot illuminate a black input.
- Growing sphere uses one virtual emitter with an animated Range. Deletion unwraps generated receivers and checks references. Custom routing, unsupported block types and manual changes to generated branches can require direct Studio editing.
- Applied edits save up to 100 conversation turns in `schema.stagehand`. Generated effect links use `schema.effects`. Both use scene extension schema 1. Review the Share panel's conversation option before distributing projects.

## Hosting

Mount `apps/studio/release/cloud/access.cjs` with its sibling `stagehand.cjs` and private Vercel Blob. The existing invite rows use `invites/<token SHA-256>.bin`. The server requires `OPENAI_API_KEY` and configured `COMMANDER_ADMIN_CODE` in the environment. `STAGEHAND_MODEL` defaults to `gpt-6.3-astra`. Verify account access before a live test. The standalone Stagehand endpoint does not issue invites.

On the Temple site use **Stagehand → AI assistant → Invite…** or **Share → Create AI invite…**. A non-modal browser form submits the masked admin code directly to the existing Temple issuer at `/api/cloud`. The default is 50 drafts for seven days. Unlimited drafts are optional. Adding project edit access requires an active owned edit link. That access can outlast the AI invite. The preview alias disables issuance.

WASM uses `temple.invite` from session storage. Native uses `STAGEHAND_URL` pointing to the trusted API endpoint and `STAGEHAND_INVITE`. Share links grant project access separately. Invite quotas are reserved before planning, including requests that later fail. Unlimited invites still expire.

AI sends the prompt, up to eight recent turns, object and fixture summaries, and filtered stack trees to the host. Only requested trees go to the provider during one optional inspection pass. The planner accepts up to 64 actions, with inspection limited to 24 layers and 48 nodes per submitted tree. Large projects can exceed request limits. The service has no edit authority or direct hardware control.

## Verification

Run `cargo test --locked -p atelier --lib precision_tests` on native Studio to compare an Inspector edit, a Stagehand proposal and an authenticated paired HTTP batch against the same two-box project. Each route changes exactly 18 existing red Color values to #366cff with the same engine diagnostics and one undo step. Only Stagehand stores an additional conversation record. The API test runs on an ephemeral loopback port with output disabled. It verifies 401 without a credential, one revision increment after pairing, 409 for a stale inverse and undo propagation to the paired client. This exercises the existing native controller endpoint. It does not grant cloud or AI access.

The Inspector and Stagehand resolve one editable base color per targeted light. A missing, ambiguous, driven or mismatched source cancels the batch. The Inspector uses the existing color audition and commit flow. Stagehand discards proposals when their scope changes and checks the project again before applying. Preview requires local capture.

The precision tests use 18 lights under two scene parents with Builder disabled. They compare the complete project across preview, apply, undo and bundle reopen. Lifecycle tests cover late responses and revoked permissions. Spatial tests cover removing muted sources and rejecting unsafe receiver changes.

- `cargo test -p atelier --lib stagehand::tests` checks Temple lamp banks, undo and redo, scope boundaries, parents, effect cleanup and recipe previews.
- `node --test apps/studio/release/cloud/access.test.cjs apps/studio/release/cloud/stagehand.test.cjs` checks quota concurrency, privacy, allowlisted actions, inspection and tint proposals. These tests use provider and storage doubles. Live API access and the deployed invite path require separate verification.
