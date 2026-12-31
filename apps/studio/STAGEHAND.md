# Stagehand planner configuration

The deployment selects one route. Changing a route requires restarting the server. Studio sends scoped project information, the prompt and recent conversation to the chosen provider. Local hosting does not imply offline inference. Codex and cloud API models can use the network and account quota. Keep secrets in the planner process environment. Never paste API keys into chat or Invite.

## Try the local planner

Start from the repository root with a built Studio web bundle. In PowerShell, set a fresh local invite and select the provider.

```powershell
$env:STAGEHAND_INVITE = node -p "require('node:crypto').randomBytes(24).toString('base64url')"
$env:STAGEHAND_URL = 'http://127.0.0.1:8751/api/stagehand'
$env:STAGEHAND_PROVIDER = 'codex'
$env:STAGEHAND_INVITE
node apps/studio/serve.cjs
```

Open http://127.0.0.1:8751/ and enter the displayed local token through Stagehand’s Invite button. For native Studio, start the executable with the same STAGEHAND_URL and STAGEHAND_INVITE in its environment. Only the planner needs provider credentials. Choose AI and start with an output-disabled example. Stop the server with Ctrl+C. Local tokens grant unlimited requests until the server stops or the token changes. Do not reuse hosted invites. One local request runs at a time.

## Available routes

| STAGEHAND_PROVIDER | Configuration | Hosts |
| --- | --- | --- |
| codex | Installed signed-in Codex executable. Optional STAGEHAND_CODEX_EXE absolute executable path. STAGEHAND_MODEL defaults to the local Codex model. | Local only |
| openai | OPENAI_API_KEY plus optional STAGEHAND_MODEL. Uses the OpenAI Responses API. | Hosted default or explicit local |
| responses | STAGEHAND_ENDPOINT must be the full trusted Responses URL. Set STAGEHAND_MODEL and a dedicated STAGEHAND_API_KEY. HTTPS required except local HTTP on 127.0.0.1. | Hosted or local |

Local serving without STAGEHAND_PROVIDER serves static files only. Hosted use retains the existing invite store and administrator configuration. Invalid routes fail before consuming quota. Browser requests cannot change the provider, model or URL. Custom providers must support the Responses request including instructions, JSON output and low reasoning effort, and return a completed message with output_text. Chat Completions-only endpoints need a separate adapter.

Codex uses a new ephemeral app-server session per response, isolated from existing chats. It requires an executable that confirms tool isolation, read-only sandbox and disabled approvals. Windows uses codex.exe. Check the installed executable without sending a model request with the isolation probe in release/cloud/codex-provider.test.cjs. Timeouts, protocol errors and unsupported versions leave the project unchanged. There is no automatic provider fallback.

The local invite is independent of hosted grants. Hosted plans can include inspection and multiple action responses for one debit. Each new repair request can consume another debit.

## Time-window inspection

Use /trace 0.04 9 41.5 to take nine offline samples spanning 41.50 to 41.54 seconds, or /sample 60 17 for an overview of the first minute. Arguments are duration in seconds, count and optional start in seconds. Both endpoints are included. The range is 0–120 seconds, minimum duration 0.01 s, with 2–33 samples. Local commands do not contact a planner.

With Lighting enabled, AI may request two distinct read-only windows on the selected block per user request. A second window can follow up on the first. Each returned measurement requires another planner request and may consume another hosted invite credit. Local measurements use the engine on a disposable copy, bounded to 512 warm-up ticks and 512 interval ticks. Stateful signals can differ from playback at another step size. A denser window improves temporal resolution inside that window only. Measurements exclude rendered frames and device output.

## Sharing and development reports

Copy transcript is local. The count excludes pending and discarded turns. A locally observed eviction at 100 turns is disclosed. Browser project sharing with chat shows the outgoing conversation for confirmation. The public project link can also reveal chat saved in older versions. Create a separate copy without chat to start fresh.

To file a report, open Share as an editor of a hosted version saved with chat. Choose Review development report. Check the redacted text for private details. Sending requires a separate consent checkbox. Save the opaque ID in the receipt and provide only this ID to the developer. Delete immediately from that receipt or later with Delete report by ID on the same project. Sending a report doesn't grant access to a project. Existing project viewers retain access to the original saved conversation.

Configure a dedicated random STAGEHAND_REPORT_SECRET of at least 32 characters on the server, separately from the invite administrator and model credentials. Without it new reports are disabled. Only provide it to authorized developers using a secret store. A developer can use the following in PowerShell with STUDIO_ORIGIN set to the trusted HTTPS deployment origin and the secret already injected in the environment.

```powershell
$report = Read-Host 'Report ID'
$headers = @{ Authorization = "Bearer $env:STAGEHAND_REPORT_SECRET" }
$body = @{ action = 'download'; reportId = $report; format = 'markdown' } | ConvertTo-Json
$result = Invoke-RestMethod -Uri "$env:STUDIO_ORIGIN/api/reports" -Method Post -Headers $headers -ContentType 'application/json' -Body $body -MaximumRedirection 0
$result.markdown
```

Use format json to receive version 1, a revision, the approved message pairs and expiresAt in Unix milliseconds. For staff deletion post only action delete and reportId with the same header. The ID alone cannot retrieve a report. Storage is private. Access expires seven days after submission. Expiry is enforced at download, with physical deletion on explicit removal or the next authorized expired retrieval. There is no scheduled purge. Redaction covers known link, credential and email patterns, so manual review remains important.

## Comparing drafts

Choose Compare original and preview or enter /compare 1.5 while a draft is visible. Camera, Top, Front and Side share the same sampled time. Toggle bounds, axes, beams and emitter volumes or paths. These are scene schematics. Beam lengths are illustrative. Mesh lighting and rendered surface brightness require a separate viewport check.

## Working in chat

Commands starting with / run in Studio in either mode. No slash command grants an AI provider permission to run editor or system commands. Type / to filter the registry. These controls use the Stagehand v1 extension and the current engine descriptors.

| Intent | Example and behavior |
| --- | --- |
| Inspect | /parameters lists the selected block and pinned controls on its active stack. Show in Stack, Inspector or Surface resolves the current descriptor and exact widget at click time. Finish open proposals before navigation. |
| Expose | /expose previews adding writable numeric, choice, switch and color controls to the selected block. Driven properties remain controlled by the driver. Select that driver for adjustments. |
| Adjust | /set Breathing speed = 0.5 uses the descriptor unit, Hz in this example. Use listed option names, on or off, or #72DEC2 for RGB. Names must be unique among available controls. Inline buttons identify one exact reference. |
| Build | /generate previews a new slider tab for exposed writable numbers on the active stack. When that stack has no definitions it first exposes eligible numeric controls on the selected block. Apply once to keep both changes. |
| Pin and recall | Pin to chat keeps a control visible across selections on that stack. /remember Sunrise stores 1–32 pinned values for the session. /recall Sunrise rechecks the same stack, bindings, current permissions, types and bounds, then previews all changed values together. Reusing a name replaces that session recipe. Pins and recipes do not travel in a saved project. |
| Trace | /trace 1 17 shows evaluated inputs, outputs and driver samples for one second. Use Show driver to navigate to an evaluated source. Missing measurements remain gaps. |
| Render | /sample 4 17 then Render fixture and layer shows the selected fixture’s combined output alongside its isolated layer at the chosen time. Scrub the samples, select a camera and choose 96, 224 or 320 pixel width. The scene mesh is static. Preview supports up to 32 fixture pixels and 550,000 scene triangles with a raster work limit. This is an approximate offline render with depth and beam haze, excluding shadows, live input and hardware calibration. |

Editing requires access to the selected stack and an approved visible draft or no pending draft. All adjustments stay in the proposal until Apply. Discard leaves the original intact. The engine and Studio validate the full candidate before publication.

For model-side discovery, inspection accepts workflow commands and a kind of search, describe, query or inspect. Supply text, op or category as appropriate, plus an offset and page limit of 1–8. Specific block inspection needs a fixture ID, one-based layer and node. Discovery returns scoped reference information. A typed proposal still passes the same validation, preview, diff and approval path.

## Stack access

Choose **Selected** to limit edits to selected fixtures or an object. **All** removes the selection limit and keeps your permissions. Selecting a lamp does not select its upstream helpers.

* **Lighting** edits physical light stacks, including receiver blocks.
* **Emitters** edits virtual fixture stacks, including helpers and their drivers. Changing a shared source affects its receivers without editing their stacks.
* **Lights** controls physical fixture setup and placement.
* **Scene** controls objects and parenting.

Select a virtual fixture and enable Emitters to change a source parameter. Leave Lighting off to protect receiver stacks. Changes that also rewire physical receivers need both permissions. “All lights” always refers to physical lights.
