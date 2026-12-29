# Hosted Studio projects
## Browser recovery

In Builder open Share and scroll to Saved versions. Each timestamp opens a read-only snapshot in a separate tab. Allow pop-ups for Studio. Use Restore as separate copy to start an independent history, then copy its new edit link. The original tab retains unsaved edits and its existing permissions. A stale editor can also use Create separate copy directly.

The snapshot fragment contains project and revision only. It confers read access to the project, including all five retained revisions. An older chat can remain in those revisions even after saving without chat. For a new audience, leave Include chat off and create a separate copy. A revision can expire when subsequent saves evict it. An expired snapshot must never silently load the latest version or open Classic.

Preview 245efa6 passed the Chrome exercise in apps/studio/release/test-recovery.cjs locally and on the public preview. Run the exported function with a fresh Playwright page, service workers blocked, a 1550 × 960 viewport and the base URL ending in a slash. The test uses the real projects handler with disposable storage. It compares the restored scene against the initial door layout, checks distinct edit authority and saves the later column layout from the original tab. The cloud service tests also simulate an interrupted write and concurrent editors. Neither test verifies live Blob durability.

## Service contract

POST /api/projects same-origin HTTPS application/json. CommonJS apps/studio/release/cloud/projects.cjs exports (req,res) and createHandler(blob). Install @vercel/blob on host. Private namespace studio/projects/v1. No deployment in this task.
- {action:"create",document:{name,bundle,extensions?}} → {id,token,rev,history}. bundle is the full engine Bundle object, output.enabled must be false. Resource keys and bytes validated. Extension payloads belong under extensions or project.authoring. No machine routes or credentials. 2,000,000 UTF-8 bytes max per document.
- {action:"open",id,token?,revision?} → {document,rev,writable,history}. Missing token opens read-only. History newest first [{rev,date}] (epoch milliseconds, five versions). Use history[0].rev for current head.
- {action:"save",id,token,base,document} → {id,rev,history}. base is current head. Conflict 409 preserves local work.
- {action:"rotate",id,token,base} → {id,token,rev,history}. Replaces edit authority. Viewer link still works.
- Use fragment #project=<id>&edit=<token> for editors, #project=<id> for readers. Remove fragment immediately. Tokens only in POST bodies. Never place in project data or logs. Errors {error:string}.

Implementation in projects.cjs. Mount as a Node function with the existing private Blob store and @vercel/blob dependency. No client or deployment configuration included. Shared copies replace machine addresses with distinct loopback targets, use UNASSIGNED for Open DMX and require output disabled. Rebind and review locally before arming. Do not send passwords or host-specific data in extension documents. The handler validates the envelope, not every Rust behavior. Import through the engine's normal validation and migration path before applying. No automatic loading or execution. Private sharing is capability-based: anyone with the ID can read all five retained revisions. Rotating only changes edit authority. Fork with create to obtain an independent reader link. Creation quota is 200/day per store in the Studio namespace. No live Blob operations tested.
