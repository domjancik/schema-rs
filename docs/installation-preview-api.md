# Installation preview API v1

Use the same authentication and Origin rules as the normal engine API. The device portal forwards this route after PIN login using its existing same-origin cookie. A directly connected client uses the engine's access header where required. Send JSON with `Content-Type: application/json`. Keep the preview bearer in the editor process or tab memory.

`GET /api/preview` probes support and returns status. Older servers return 404. `POST /api/preview` accepts these bodies. Example integers refer to the authored revision and to a sequence local to the active lease.

```jsonl
{"action":"start","expected_revision":12}
{"action":"update","lease":"<lease>","expected_revision":12,"seq":1,"command":{"type":"set_dimmer","fixture":"fixture-1","value":0.5}}
{"action":"keepalive","lease":"<lease>"}
{"action":"cancel","lease":"<lease>"}
{"action":"commit","lease":"<lease>","expected_revision":12,"seq":1}
```

Successful calls return HTTP 200 and a JSON object. Start returns the unpredictable lease and sequence 0. Update and Keepalive return the last accepted sequence without returning the lease. GET, Cancel and Commit omit both lease and sequence.

```jsonl
{"version":1,"revision":12,"active":false,"expires_in_ms":0}
{"version":1,"revision":12,"active":true,"expires_in_ms":15000,"lease":"<lease>","seq":0}
{"version":1,"revision":12,"active":true,"expires_in_ms":15000,"seq":1}
{"version":1,"revision":13,"active":false,"expires_in_ms":0}
```

- One editor can hold the installation lease. Start uses the current authored revision. The lease lasts 15 seconds on the server's monotonic clock. Send Keepalive about every five seconds when the editor is still open. An accepted Update also renews the lease. Cancel, expiry, server shutdown, authored revision changes and plugin-registry changes discard the draft. Preview responses are marked `no-store`.
- Update applies a **delta to the current draft**. Serialize updates and increment `seq` by exactly one for each accepted update. After an ambiguous timeout, Keepalive reports the last accepted sequence if the lease is still valid. A rejected command leaves the draft and sequence intact. Version 1 accepts fixture-stack edits, fixture-layer replacements and enablement, fixture dimmer edits, and batches of those commands. Output, patch, input events, history, director changes, and project replacement are outside this contract.
- The real engine evaluates the draft beside the live graph. Once updated, the draft supplies DMX buffers through the installation's existing output configuration. Output enablement stays under authored control. Blackout, channel testing and output focus take precedence. Draft node actions are evaluated as part of the graph but never dispatched. `/api/state` and `/api/state/compact` keep publishing the authored graph and its capture. They are suitable for detecting other editors' revisions.
- Commit requires the original authored revision and the **last accepted** sequence. A changed draft creates one authored undo transaction and becomes eligible for normal session persistence. It does not invoke a named project save. Cancel and expiry reveal the live graph, which continued running during the lease. A no-op commit leaves history and revision intact.
- Errors include `401` for authentication, `403` for an invalid Origin or wrong lease, `409` for a taken or expired lease or a revision/sequence conflict, `422` for unsupported/invalid edits, and `503` for engine unavailability or an update barrier. Action errors carry `{"error":"…"}`. Standard HTTP JSON extraction and authentication errors can have their own response format.

For a disposable test, run `cargo test --locked --test installation_preview`. The test starts an isolated project, binds an ephemeral loopback capture socket, and verifies the actual routed Art-Net bytes. It also checks that draft changes stay out of checkpoints and history.
