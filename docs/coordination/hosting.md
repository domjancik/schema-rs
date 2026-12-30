# Hosted Studio projects

## Invite-gated AI on Temple Builder previews

The owner approved invite-gated AI on all Temple Builder previews on 30 December 2026. Keep the provider key and administrator code in the server environment. The host checks both configuration and authorization. Open **Share → Create AI invite…** and enter the administrator code there. The default is 50 drafts. Unlimited invites can incur charges until expiry or revocation. Project editing is a separate opt-in. Use the public testing site when creating links for people without Vercel accounts.

The browser test in `apps/studio/release/test-invite-admin.cjs` uses the public Preview origin with intercepted requests, a disposable store and a simulated planner. It checks the full issue, use and revoke sequence. The test must never send its administrator code to a live endpoint. No model credentials or invite URLs belong in the release record.

## Send selected Stagehand messages

On desktop, open **Share → Share chat only…** after a completed exchange. The newest exchange starts selected. Review the messages, choose **Include** or **Included** to toggle an exchange, then choose **Save selected text**. Studio writes a new UTF-8 file named `stagehand-<id>.txt` in the saves folder. Send that file to share only the selected prompts, replies and statuses in conversation order. Saving text does not upload anything or change your next portable export. If the conversation changes, open the picker again.

In the web Builder, open **Share → Share chat only…**. The latest completed exchange starts checked. Review the text, select any other exchanges and choose **Copy chat link**. For a long conversation, select fewer messages or choose **Copy text**. This works without saving or granting access to the project.

The link contains readable text in its URL fragment. Anyone with the link can read, change or forward the snapshot. It cannot be revoked. Check for private details even though the picker masks common access links. The viewer treats messages as plain text and does not verify the sender. It does not load the project or call the model. A snapshot cannot recover a conversation omitted from a previous save.

## Browser recovery

Stagehand masks common pasted Schéma access links and key-shaped strings in outgoing AI context and supported conversation records on shared projects and portable copies. Local history keeps the original text. Check for private details before sharing. This filter cannot recognize every credential or inspect arbitrary attachments, unknown extension formats or previous saves.

If saving stalls, keep the current tab open. In **Share**, choose whether the file should include chat, then select **Download backup**. The download works while the upload is still waiting. It creates an independent portable project with the applied scene and effects. To check the file without losing your current work, open Studio in another tab, go to **Projects** and import the downloaded `.schema.json` file. After Studio has loaded, this also works offline.

The backup has no edit link. Downloading does not acknowledge a server save or cancel an upload. When the connection returns, check the original link before attempting another save. Each link keeps the last five successful versions. Keep portable copies of milestones you want to retain longer.

Choose **Share → Refresh saved versions** to check for newer saves, chat disclosure and changes to your edit permission. The check reads the revision list without loading anyone else's document, writing the clipboard or changing your undo history. It keeps the version you started from as the basis of your local edits.

If another editor saved first, Studio rechecks that list after a conflict. **View latest in a new tab** opens the latest listed version as a read-only snapshot. The original tab keeps your draft. **Create separate copy** saves your work to its own link. If previous versions contain chat, the default button reads **Create copy without chat**. The original edit link still leads to the other editor's saved project. Studio never automatically merges the drafts or retries a conflicting save.

Once a newer version is known, Save and Replace edit link are unavailable in that older tab. A replaced edit permission also removes Copy edit link. If the network check fails, retry Refresh saved versions when back online.

In Builder open Share and scroll to Saved versions. Each timestamp opens a read-only snapshot in a separate tab. Allow pop-ups for Studio. Use Restore as separate copy to start an independent history, then copy its new edit link. The original tab retains unsaved edits and its existing permissions. A stale editor can also use Create separate copy directly.

The snapshot fragment contains project and revision only. It confers read access to the project, including all five retained revisions. A revision can expire when subsequent saves evict it. An expired snapshot must never silently load the latest version or open Classic.

## Sharing conversation history

**Next save · No chat** is the default. Choose **With chat** to include the Stagehand conversation, including answers since the last applied edit. Pending previews and discarded proposals stay private. The switch applies to both server saves and Share downloads. Downloading leaves the switch unchanged. A successful server save resets it to No chat. Anyone who can read the link can still read any chat left in older versions. The Share panel marks affected links and versions using the last server response. Another editor can change the shared history after that response.

For a new audience, choose **Create copy without chat**. This saves the current project under new view and edit capabilities, without the prior history. Share the new link. The original link retains its permissions. AI invites are separate. Never include credentials in authored fields, custom extensions or conversations.

Preview 245efa6 passed the Chrome exercise in apps/studio/release/test-recovery.cjs locally and on the public preview. Run the exported function with a fresh Playwright page, service workers blocked, a 1550 × 960 viewport and the base URL ending in a slash. The test uses the real projects handler with disposable storage. It compares the restored scene against the initial door layout, checks distinct edit authority and saves the later column layout from the original tab. The cloud service tests also simulate an interrupted write and concurrent editors. Neither test verifies live Blob durability.

## Service contract

### Switch or roll back the testing alias

The integration release owner runs this from `apps/studio`. Keep both build folders from `release/preview.mjs`, including each `deployment.json` and `site`. Use the linked Temple Builder directory and authenticated Vercel CLI. Set `VERCEL_CLI` to the CLI JavaScript entry point when using Node directly on Windows.

```sh
node release/test-rollback.cjs "$PRIOR/site" "$CURRENT/site"
node release/switch-preview.mjs "$LINKED" "$CURRENT" "$PRIOR"
```

The first command uses loopback and a disposable Chrome profile. It updates the service worker, saves a door, rolls back, reopens the project, restores the candidate offline and compares local project storage. The second command checks the packaged file digests, Vercel project, deployment IDs, commit and version metadata, readiness, production isolation and the public preview response. It does not write by default.

For an authorized switch, append `--apply` to the second command. Only the fixed Studio preview alias can change. The tool rechecks its source immediately before assignment. Run one switch at a time because the alias service has no atomic compare-and-swap. If verification fails after assignment, inspect the alias and public version before retrying. To return to the newer build, reverse the two build arguments and repeat the checks. No project files or saved revisions are rewritten.

The packaged 769d971 and 424e7ba previews passed the Chrome rehearsal. The live switch to 769d971 also exercised the guarded alias write. Run `node --test release/switch-preview.test.mjs` without credentials to simulate both successful and rejected switches.

### Live preview handoff

On 10a27de, the browser deliberately received incomplete JSON after a successful creation. Recovery returned the same project, edit credential and first revision. An independent editor opened 883 triangles, added a column and saved 893. The stale tab received HTTP 409, refreshed history and kept its local 883-triangle document. The latest snapshot opened read-only without an editor token. Fresh viewer, first-version and editor sessions reopened 893, 883 and 893 triangles respectively. Four storage read retries were logged during the live exercise. The provider-level cause remains unknown.

The handler retries a failed storage read after 200 ms and 600 ms. Each attempt repeats the revision checks. Only receipt recovery retries a missing record. A conflict, authorization failure or failed write is never automatically replayed. If the service stays unavailable, save a portable backup.

The [30 December preview](https://schema-temple-builder-7m01x2zeb-domjanciks-projects.vercel.app) at `b099e5b` passed the handoff using public Chrome sessions and the matching handler backed by disposable storage. An editor added a column after a 883-triangle scene was shared. The original tab received HTTP 409 and kept its 883 triangles. View latest opened the listed 893-triangle revision without a writer token or opener. Separate viewer, snapshot and editor contexts recovered the expected 893, 883 and 893 triangles. No project was retained on the live service. [Previous preview](https://schema-temple-builder-o1ckews9x-domjanciks-projects.vercel.app).

The loopback conflict test in `release/test-recovery.cjs` also publishes another version after the conflict, refreshes, opens that specific revision and saves the local door edit under a fresh project ID. It checks that the original history and local undo count survive and that no request silently advances the local save point.

### When a save reply is lost

After a timeout, interrupted response or server error on a final save or edit link replacement, Studio requests version metadata once. It never retries the write automatically. A newer version might be yours or another editor’s. **View latest in a new tab** opens a read-only snapshot. Compare it with your local work before choosing **Create separate copy**. If Studio cannot verify the save, use **Download backup** before leaving the tab. Choose whether to include chat first.

An interrupted link replacement can leave the old link invalid and the new one unavailable. Studio drops the old editing controls when the server confirms revocation. Keep your changes in a new copy.

For a new project or independent copy, the browser generates a fresh 24-byte random receipt in memory. Treat `creationKey` like a private edit link. Never log request bodies. The server derives separate view and editing capabilities from the receipt. Only the usual project ID and editing credential digest are stored. Older clients can still create projects without receipts.

If the first publication response is lost, Studio sends one metadata request with the receipt. Recovery requires a published first version less than five minutes old and unchanged editing access. It cannot restore a rotated link, an unfinished upload or a project with later saves. No document or file chunks are sent again. Closing the tab loses the in-memory receipt. A sustained outage can still leave a project without a usable link. Use **Download backup** if the save remains unconfirmed.

Run `node --test --test-name-pattern=Share.recovers release/workspace.test.cjs` from `apps/studio` to exercise single and multipart publication with a truncated response. For the opt-in live handoff below, pass `loseCreationReply:true` alongside `createTestProject:true` to interrupt the reply after storage commits.

Run `node --test --test-name-pattern=lost.save.reply release/workspace.test.cjs` from `apps/studio`. The handler commits to a disposable store before the browser gets truncated JSON. The test checks the request order, local geometry and history, read-only reopening, independent copy and loss of the replacement edit link.

On `a42613fd113a`, the first run saved and read a project but timed out before confirming geometry. A second run waited for the interactive controls and passed on the public test alias with real storage. It saved a 739-triangle Temple with an added door, copied the edit and view links into test memory, and opened the editor in a separate browser context with no invite. Adding a column and saving gave 749 triangles. The original editor received HTTP 409 on a stale save and retained its local scene. After closing both editor contexts, a fresh reader opened the latest 749 triangles without a save action, a read-only snapshot opened 739, and a new editor could still save. This verifies read-after-write across independent sessions. It does not establish long-term retention.

To repeat, call `require('./test-hosted.cjs')(browser,{createTestProject:true})` from the release directory using a disposable Chromium browser. Each run creates one retained sample on the preview service. Never print capabilities, save traces or use real project data. Use the disposable recovery tests by default.

Preview `a42613fd113a` passed the following checks in Chrome with service workers blocked and a 1550 × 960 viewport. Tests used the deployed browser UI, the matching project handler and disposable storage. Live Blob durability and paid AI calls were outside this run.

- `test-recovery.cjs(page, base, {privacy:true})` as an exported function saves with and without chat, checks history warnings, creates an independent copy and removes a simulated AI grant. A fresh browser context opens the new link and saves a column without AI access. Run again in a fresh context with default options to check recovery and the original project.
- `require('./test-portable.cjs').conversation(page)` on a fresh Temple page with motion inspection checks the default, explicit inclusion and renewed exclusion of chat. It decodes all archive objects and checks the prompt, reply, test invite marker and lighting content.

### Large project resources

Use the normal Share controls. Saved versions include the committed project and saved library stacks. Changes visible only in Stagehand Preview stay local until Apply. The Studio client transfers resource sets over 256 KiB and all projects with attached files in up to four parts of 2 MiB each. Smaller sets without attachments stay inside the 2,000,000-byte document limit. The combined limit is 8 MiB and 256 files. Share shows the attachment count. All attached bytes are shared, including retained resources left after removing an object. Inspect the portable archive before sharing unfamiliar files. The chat switch controls Stagehand conversation data and cannot redact arbitrary third-party files.

1. Create or save with empty bundle resources and an ordered `files` list. Bundle resources use `[name, length]`. Studio attachments use `["studio", name, length]`. These namespaces are separate. The local editor history file is reserved. The handler validates the document and returns an upload ID plus project ID and, on creation, an editor token. Only the file manifest is staged. The current head stays readable.
2. Send sequential `upload` requests with the editor token, original base revision, upload ID, zero-based index and base64 data. Each accepted part is a private object with an independent random key. The server records its length and SHA-256 checksum. Finish with `publish` and the document. The last conditional write exposes the revision. A changed base, newer upload, editor rotation or expired ticket requires saving again.
3. Open with `transfer:1` and `studioFiles:1`. Fetch each `download` by project ID, pinned revision and index. An inventory of empty attachments needs zero downloads. The server verifies stored bytes and Studio reassembles and validates the whole bundle before switching projects. Older clients receive an update prompt for unsupported inventories.

A replacement or rotation drops the pending upload. The server attempts to remove unreachable objects after publication, rotation, replacement or version eviction. Abandoned creates and failed deletions can leave private storage behind. Ticket expiry after 30 minutes prevents publication and does not itself reclaim storage. The creation quota applies when starting a new upload. Run `test-recovery.cjs` with `{large:true}` to check a two-part GLB and read-only revision recovery using disposable storage.

### Project API

POST /api/projects same-origin HTTPS application/json. CommonJS apps/studio/release/cloud/projects.cjs exports (req,res) and createHandler(blob). Install @vercel/blob on host. Private namespace studio/projects/v1.
- {action:"create",document:{name,bundle,extensions?},includeChat?} → {id,token,rev,history}. bundle is the full engine Bundle object, output.enabled must be false. Resource keys and bytes validated. Extension payloads belong under extensions or project.authoring. No machine routes or credentials. 2,000,000 UTF-8 bytes max per document.
- {action:"open",id,token?,revision?} → {document,rev,writable,history}. Missing token opens read-only. History newest first [{rev,date,chat}] (epoch milliseconds, five versions). Use history[0].rev for current head. The boolean indicates the presence of a Stagehand record without exposing its text in the list.
- {action:"save",id,token,base,document,includeChat?} → {id,rev,history}. base is current head. Conflict 409 preserves local work. Explicit false removes schema.stagehand at both supported document locations. Omission preserves legacy client behavior.
- {action:"rotate",id,token,base} → {id,token,rev,history}. Replaces edit authority. Viewer link still works.
- Use fragment #project=<id>&edit=<token> for editors, #project=<id> for readers. Remove fragment immediately. Tokens only in POST bodies. Never place in project data or logs. Errors {error:string}.

Implementation in projects.cjs. Mount as a Node function with the existing private Blob store and @vercel/blob dependency. No client or deployment configuration included. Shared copies replace machine addresses with distinct loopback targets, use UNASSIGNED for Open DMX and require output disabled. Rebind and review locally before arming. Do not send passwords or host-specific data in extension documents. The handler validates the envelope, not every Rust behavior. Import through the engine's normal validation and migration path before applying. No automatic loading or execution. Private sharing is capability-based: anyone with the ID can read all five retained revisions. Rotating only changes edit authority. Fork with create to obtain an independent reader link. Creation quota is 200/day per store in the Studio namespace. No live Blob operations tested.

## Compatibility and portable handoff

Projects → Check compatibility builds the selected portable file and the lighting-only export in memory. The report lists installed editors, objects needing other editors and protected record names. It omits record contents. The report closes on revision, export preference or editor changes. This check does not assess live output readiness, cloud permissions or recipient hardware.

For a handoff use Save portable. On desktop the Share panel writes the same file into saves. Chat is omitted by default. Include chat once applies to the next successful portable export. The compatibility check does not consume that choice. On the web it expires when the download request is issued, even if the browser later cancels the download. Existing local projects, cloud versions and full engine bundle exports have independent retention behavior.

## Classic Temple links

Temple Preview also accepts original bookmarks directly. A link to `/classic.html` or a Classic `version` opens a detached import. An unversioned `#project` first looks up the Studio project. Only a missing Studio record permits a read of the Classic store. A Studio `revision` never falls back. Failed reads and writes do not switch stores. Classic imports ignore the incoming edit and invite tokens. Save a new shared project for independent editing.

Open Share → Import Classic link in the browser. Paste a project or version URL from https://schema-temple-builder.vercel.app/ or its /classic.html page. Allow pop-ups for Studio. A project link lists up to five retained versions. Choose a date to open a local copy in a new tab or cancel to return to Share. A version link opens its exact copy directly. Both paths leave the original project and unsaved work in the first tab untouched. Use Projects to review the import notes and save a portable file, or Share → Create shared project to start an independent history with fresh links. Conversation import is local. New shared copies exclude chat by default.

The browser extracts the Classic project ID and optional version only. It never navigates to the pasted URL. Edit and invite values are discarded. The reader uses the existing view capability at projects/<id>.bin, requires the same private store as Classic, and never writes there. The history request reads only revision IDs, dates and chat presence into the browser. Only display labels enter the panel. The selection pins the listed revision, even when another editor saves while the picker is open. A missing scene layout can fall back to the committed authoring layout. Conflicting or malformed layouts cannot silently replace a good copy. An expired revision fails explicitly. The Rust reader applies the same conversion and safety checks as file import. When both layouts are present and disagree, Projects asks which complete layout to use for the new copy. The original link retains both. Ordinary production links retain the Classic fallback. For desktop, use Projects → Open file with the original JSON.

## Local revisions and recovery

### Browser storage limits

The browser tries to save each local project and recovery copy in the original folder format. If localStorage reports a quota error, Studio tries a smaller lossless copy of the same row. It keeps undo, redo, project files and attachment bytes. It never deletes another project to make room. If the compressed copy also fails, use **Projects → Save portable** to download your current work, or **Share** to save on the server. Keep the tab open until you have a copy.

The browser-only prefix `schema-folder-zlib-v1:` marks a base64 zlib stream of the original folder JSON. The uncompressed row is limited to 32 MiB on both fallback write and decode. Ordinary writes, desktop projects, portable files and hosted versions keep their previous formats. Builds before `5df52c532c69` cannot read compressed rows. Before rolling back, open any affected project in this version or newer and save a portable copy. Do not clear site data to troubleshoot a missing project.

Run the Chrome workspace checks with `--test-name-pattern=Local` for both original and compressed recovery. The forced quota test first refuses both writes, checks the original row, then allows only compressed saves. It verifies the old data in the backup, damages the new row and recovers the earlier stack library under a new identity.

### Recover a previous version

Choose **Projects → Recover previous as copy** to open the previous local save as an unsaved draft. If the current project has unsaved changes, select the action again to discard them. **Save** writes a fresh project ID. Neither the newer revision nor its backup is rewritten. The recovered copy opens with output disarmed, no active share and a fresh chat export choice.

If the current folder disappears or its manifest cannot be read, open Projects or refresh the list. **Recover copy** appears for an available backup with a matching identity. If the manifest opens but Studio cannot read the editor history, try opening the project to expose its recovery row. The backup must itself pass normal load checks. This recovers an earlier saved revision, not edits that were never saved.

Studio compares the open revision against the authored bundle, editor history and **all** Studio attachments before saving an existing project. When another editor changes any of them, reopen the project to load their revision or choose **Save copy** to preserve the current draft under a fresh ID. Copy snapshots the open files even if the source folder has changed or is unavailable. History without attachment slots inherits the opened inventory. Explicit slots still distinguish a revision with no attachments from one with attachments.

Native Studio holds an OS file lock on `.schema-studio.lock` through comparison, backup, publication and readback. The file stays outside the manifest and portable export. Closing Studio releases the lock even after a crash. New native saves claim an unused folder. Other programs must cooperate for locking to provide exclusion.

Browser Studio requests an exclusive Web Lock per local project ID while saving an existing or imported identity. It rechecks the open revision after acquisition and releases the lock after readback. Save + export runs under the same grant. A busy tab gets a retry or copy message without writing or downloading anything. Changing the open project or choosing Save copy cancels pending work. A request expires after ten seconds or on page hide. New copies allocate independent IDs. Browsers without Web Locks keep the stale-revision check but cannot exclude simultaneous writes. Tabs using older builds and other programs must cooperate for exclusion. Hosted projects use the server revision check. The preview remains capture-only.

## Rechecking a shared link

Studio checks the server’s retained version IDs and chat flags before copying a link. A view check sends only the project ID. An edit check includes its editing credential. If the list changed, review the updated disclosure before choosing Copy again. An expired snapshot cannot be copied and a replaced edit link loses its editing controls. Checking a link leaves the local document and its save revision alone. An outdated Save still conflicts.

When including editing in an AI invite, Studio checks before submitting the administrator code. A changed history requires review and a fresh code entry. The link still points to a shared project whose editors can save new versions later. For an independent history choose **Create copy without chat**.

## Changes during an upload

In the browser, **Share → Create shared project** uploads the committed project. On an editable project **Save local changes** stores another version. The status compares the local authored revision at the start of the last successful upload or open with the current project. The check uses the same content fingerprint as folder revision labels, including library edits. Undo and redo can return to the shared save point. A change during upload stays local and a failed save leaves the previous save point intact.

This indicator tracks local edits only. It does not monitor other editors or imply that private conversation, output authorization or a Stagehand preview was uploaded. New versions still check the server’s expected revision.

## Reading older hosted extensions

Early hosted documents can carry a map of extension records next to the engine bundle. On open, [Studio](../../apps/studio/src/cloud.rs) merges those records into the candidate scene before validation, editor activation or link acceptance. An unversioned namespace uses the existing scene default of schema 1. Provider payloads remain intact. An unreadable known record or unavailable provider follows normal project protection rules. Identical duplicates agree. Distinct values under one namespace, invalid namespace names and malformed maps stop the open. The original link is left alone.

The browser retains the original locations of those fields for an in-place server save. It derives the outgoing values from Rust’s current privacy-filtered project. Independent copies and portable files use the standard scene extension partitions. A failed open discards the pending link. If a project needs channel review, it can be imported as a local copy without attaching write permission to the previously open document.

[Two-profile transfer](../../apps/studio/release/test-share-files.cjs) checks portable export with and without the older conversation record, saved stacks and binary attachments. [Hosted recovery](../../apps/studio/release/test-recovery.cjs) exercises an existing editor, a new copy and conflicting records.

## Local copies of a hosted project

**Projects → Save** keeps the current shared connection. It saves locally. Use **Share → Save local changes** to publish to the server. **Projects → Save copy** creates a new local identity and disconnects it from the original hosted project. Use **Create shared project** to give the copy its own links. The original link still works for its recipients. A request already delivered to the server may still finish on the original project.

The copy retains committed Stagehand history. Its portable and hosted chat choices start off, pending proposals and one-time approvals expire, and late replies cannot apply to the copy. A failed local copy retains the original connection. **Save + export bundle with chat** is the full engine bundle and includes that conversation. For distribution choose **Save portable** with chat omitted, or **Export lighting only** for playback.
