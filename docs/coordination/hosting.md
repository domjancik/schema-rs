# Hosted Studio projects
## Browser recovery

In Builder open Share and scroll to Saved versions. Each timestamp opens a read-only snapshot in a separate tab. Allow pop-ups for Studio. Use Restore as separate copy to start an independent history, then copy its new edit link. The original tab retains unsaved edits and its existing permissions. A stale editor can also use Create separate copy directly.

The snapshot fragment contains project and revision only. It confers read access to the project, including all five retained revisions. A revision can expire when subsequent saves evict it. An expired snapshot must never silently load the latest version or open Classic.

## Sharing conversation history

**Next save · No chat** is the default. Choose **With chat** to include the Stagehand conversation once. A successful save returns the switch to No chat. The switch affects the next upload only. Anyone who can read the link can still read any chat left in older versions. The Share panel marks affected links and versions using the last server response. Another editor can change the shared history after that response.

For a new audience, choose **Create copy without chat**. This saves the current project under new view and edit capabilities, without the prior history. Share the new link. The original link retains its permissions. AI invites are separate. Never include credentials in authored fields, custom extensions or conversations.

Preview 245efa6 passed the Chrome exercise in apps/studio/release/test-recovery.cjs locally and on the public preview. Run the exported function with a fresh Playwright page, service workers blocked, a 1550 × 960 viewport and the base URL ending in a slash. The test uses the real projects handler with disposable storage. It compares the restored scene against the initial door layout, checks distinct edit authority and saves the later column layout from the original tab. The cloud service tests also simulate an interrupted write and concurrent editors. Neither test verifies live Blob durability.

## Service contract

### Live preview handoff

On `a42613fd113a`, the first run saved and read a project but timed out before confirming geometry. A second run waited for the interactive controls and passed on the public test alias with real storage. It saved a 739-triangle Temple with an added door, copied the edit and view links into test memory, and opened the editor in a separate browser context with no invite. Adding a column and saving gave 749 triangles. The original editor received HTTP 409 on a stale save and retained its local scene. After closing both editor contexts, a fresh reader opened the latest 749 triangles without a save action, a read-only snapshot opened 739, and a new editor could still save. This verifies read-after-write across independent sessions. It does not establish long-term retention.

To repeat, call `require('./test-hosted.cjs')(browser,{createTestProject:true})` from the release directory using a disposable Chromium browser. Each run creates one retained sample on the preview service. Never print capabilities, save traces or use real project data. Use the disposable recovery tests by default.

Preview `a42613fd113a` passed the following checks in Chrome with service workers blocked and a 1550 × 960 viewport. Tests used the deployed browser UI, the matching project handler and disposable storage. Live Blob durability and paid AI calls were outside this run.

- `test-recovery.cjs(page, base, {privacy:true})` as an exported function saves with and without chat, checks history warnings, creates an independent copy and removes a simulated AI grant. A fresh browser context opens the new link and saves a column without AI access. Run again in a fresh context with default options to check recovery and the original project.
- `require('./test-portable.cjs').conversation(page)` on a fresh Temple page with motion inspection checks the default, explicit inclusion and renewed exclusion of chat. It decodes all archive objects and checks the prompt, reply, test invite marker and lighting content.

POST /api/projects same-origin HTTPS application/json. CommonJS apps/studio/release/cloud/projects.cjs exports (req,res) and createHandler(blob). Install @vercel/blob on host. Private namespace studio/projects/v1. No deployment in this task.
- {action:"create",document:{name,bundle,extensions?},includeChat?} → {id,token,rev,history}. bundle is the full engine Bundle object, output.enabled must be false. Resource keys and bytes validated. Extension payloads belong under extensions or project.authoring. No machine routes or credentials. 2,000,000 UTF-8 bytes max per document.
- {action:"open",id,token?,revision?} → {document,rev,writable,history}. Missing token opens read-only. History newest first [{rev,date,chat}] (epoch milliseconds, five versions). Use history[0].rev for current head. The boolean indicates the presence of a Stagehand record without exposing its text in the list.
- {action:"save",id,token,base,document,includeChat?} → {id,rev,history}. base is current head. Conflict 409 preserves local work. Explicit false removes schema.stagehand at both supported document locations. Omission preserves legacy client behavior.
- {action:"rotate",id,token,base} → {id,token,rev,history}. Replaces edit authority. Viewer link still works.
- Use fragment #project=<id>&edit=<token> for editors, #project=<id> for readers. Remove fragment immediately. Tokens only in POST bodies. Never place in project data or logs. Errors {error:string}.

Implementation in projects.cjs. Mount as a Node function with the existing private Blob store and @vercel/blob dependency. No client or deployment configuration included. Shared copies replace machine addresses with distinct loopback targets, use UNASSIGNED for Open DMX and require output disabled. Rebind and review locally before arming. Do not send passwords or host-specific data in extension documents. The handler validates the envelope, not every Rust behavior. Import through the engine's normal validation and migration path before applying. No automatic loading or execution. Private sharing is capability-based: anyone with the ID can read all five retained revisions. Rotating only changes edit authority. Fork with create to obtain an independent reader link. Creation quota is 200/day per store in the Studio namespace. No live Blob operations tested.
