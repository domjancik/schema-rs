# Studio remote editing

Remote access is opt-in. The native node and desktop host share a paired HTTP adapter, the engine command model, preview leases, history and performance controls. No UI assets are needed for an embedded host.

## Desktop

Enable the Cargo feature `remote` with default features off on native desktop targets. Keep the WASM client free of listener dependencies.

- Start `remote::Server::start(addr, pin, origins)?` on explicit local enable. Bind the desired interface. The PIN is four ASCII digits. Pass an empty list for native clients only or one or both exact HTTPS origins below. Show the address from `addr()` in the pairing QR. Never put a PIN or token in a URL.
- On the session owner thread call `server.pump(&mut session, json!({"active": active, "stopping": stopping}))` before the normal `session.advance(dt)`. The queue holds 32 requests and serves at most four per pump. A client times out after three seconds. Re-read state before retrying a timed-out mutation.
- After the normal advance call `server.preview_snapshot(&session, dt)` each frame. Use its snapshot when present, otherwise the live snapshot. Keep local safety gates, sender and persistence on their existing paths. Never cache a preview across frames. The only extra evaluation is the temporary draft during a lease. The host remains responsible for publication, local edit reconciliation, autosave and physical output. Do not start another Runtime.
- `revoke()` invalidates all sessions and clears the draft. Call it before replacing a session or switching documents. New logins remain possible. `stop()` closes the listener and revokes sessions. Restart with a fresh PIN to rotate it. Dropping the server stops it.

## Existing nodes

Use a build containing this adapter. Set the existing `SCHEMA_TOKEN` and opt in with `SCHEMA_STUDIO_ORIGINS=https://schema-studio.domj.net,https://schema-preview.domj.net`. Choose only the origins you trust. The captive portal additionally requires the same origins in a `studio_origins` JSON array in its configuration. Its admin cookie and admin PIN are separate from pairing. It forwards only the paired API paths and never substitutes its privileged token for cross-origin requests. Keep the upstream bound to loopback behind the portal.

The listener speaks HTTP. For encrypted LAN transport put it behind trusted HTTPS termination, retain the original Origin and token headers, and disable request body and credential logging. Browser local-network permission may still be required. Permission and CORS do not encrypt traffic. Do not expose this listener to the public internet. A short PIN is appropriate only within a trusted network.

## Paired API

Use requests without cookies, redirects or query strings. GET /api/remote/login returns version 1 and auth pin or token. POST JSON with a single string field `pin` containing the engine credential in either case. The reply contains `token` and `expires_in` (28800 seconds). Use X-Schema-Token on subsequent requests from the same origin. The session token is memory-only on the host. POST /api/remote/logout invalidates it and returns 204. Failed attempts are limited to five per peer and 32 globally per minute. A proxy shares its peer budget.

GET /api/state or /api/state/compact reads the authored session. GET /api/remote/output reports the host output state. POST /api/command requires the current expected_revision and a preview-safe stack or dimmer command. GET and POST /api/preview, /api/history and /api/performance use the existing node bodies. An active draft is bound to the login and lease. Heartbeat before its 15-second expiry. Stale revisions return 409. Release a draft before history edits or performance captures. Changes to routing, arming, fixture setup and director stacks require local operation. The ordinary administrator API remains separate.

## Verification

Run `cargo test --locked --lib --test remote --test installation_preview` and `python -B tests/captive_portal_test.py`. After building the debug binary, set PLAYWRIGHT_MODULE to an installed Playwright package and run `node tests/remote-browser.cjs`. This uses isolated Chrome contexts with granted local-network permission, locally fulfilled HTTPS test pages, and temporary loopback hosts. It does not test live site delivery or certificate provisioning.
