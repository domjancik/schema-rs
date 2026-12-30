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
