# Live position takeover

`Modify.Position.Takeover` wraps an ordinary Position-producing child, such as `Create.Position.Bezier`. Its output feeds normal position consumers, including typed Fuel and Sparks emitters. Automatic animation continues evaluating during live control. This is native Rust and works in native hosts and browser WASM.

```yaml
name: Touch-controlled movement
stack:
  Spatial.Emit.Fuel:
    System: road/0/2
    in:
      - Modify.Position.Takeover:
          Input: play-emitter-1-left
          Minimum: [-5, 0, 0]
          Maximum: [5, 4, 10]
          Attack: 0.12
          Release: 0.6
          in:
            - Create.Position.Bezier:
                P0: [-3, 0.2, 0]
                P1: [-1, 0.5, 3]
                P2: [1, 0.5, 7]
                P3: [3, 0.2, 10]
                Duration: 10
                Ping Pong: true
```

Each paired emitter lane uses a distinct stable Input identifier. Minimum/Maximum clamp manual XYZ input in metres; automatic positions remain the author's responsibility. Attack is an exponential smoothing time constant in seconds (zero is immediate). Release is a smoothstep transition duration to the **currently evaluated** automatic position. Both are bounded to 0..10 seconds. Without an incoming Position the automatic fallback is the fixture's setup position. Other bank attributes are preserved.

## Input protocol

Use existing authenticated native `POST /api/inputs`, browser `BrowserEngine.request('/api/inputs', JSON.stringify(event))`, or `Command::Input`:

```json
{"type":"position_takeover","name":"play-emitter-1-left","owner":"opaque-phone-id","position":[1,0.5,4]}
```

This acquires or renews a two-second monotonic lease. Send updates while dragging and a heartbeat at least once a second while holding still. Send `position:null` to release. Another owner cannot move a held control; its stale release is ignored. A disconnected controller expires and returns to automatic movement, even with the simulation clock paused. Input names permit 1..96 ASCII letters/digits/underscore/hyphen; owners 1..64. Coordinates must be finite and bounded by one million metres before the block's tighter authored clamp. At most 32 active named controls are held; expired entries are reclaimed on input.

Ownership is arbitration, not authentication. Public interfaces must allowlist their currently connected tool/lane names, validate their public interaction contract, and use their normal authenticated transport. Do not expose arbitrary engine inputs to public clients. Coalesce pointer movement, keep request order, and release on pointer-up/cancel, lost capture, hide/close and tool removal. Do not let queued pre-release moves reacquire a released control.

Input events change neither authored revision nor Undo. Leases and smoothing state are skipped in serialized sessions; loading a session resumes automatic movement. The informational last snapshot may contain the previous displayed status until the first evaluation, but cannot restore active ownership.

## Map feedback

`Engine::position_takeovers()` returns lightweight statuses keyed by exact `fixture/layer/node`, each containing `input`, `phase` (`automatic`, `live`, `returning`), optional `owner`, `automatic_position` and actual `position`. This keeps paired lanes distinct even when their banks are merged. Normal per-node snapshot banks also carry `channels['Position takeover']` for Studio inspection; a merged parent bank may retain only its final child's status, so it is unsuitable as a multi-resource index. Play owns the map, camera/projection, touch UX and scoped binding.

Native regression tests: `cargo test --test position_takeover`. Actual Chrome/WASM test: build `schema-web` for wasm32-unknown-unknown, run wasm-bindgen with `--target web --out-dir target/takeover-wasm`, then `node tests/position-takeover-browser.cjs` with `PLAYWRIGHT_MODULE` configured. All examples and verification keep physical output disabled.
