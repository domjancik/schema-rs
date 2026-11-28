# Per-pixel scripts

`Script.Pixel` is a Schéma extension for small custom LED patterns. Prefer native blocks for effects they already provide. A single block is stored in ScenicScript; it does not expand into a separate authored block for every LED. The same implementation runs in native hosts and the browser worker.

```yaml
name: Red gradient
stack:
  Script.Pixel:
    Code: "u"
    Color: "#ff0000"
```

Return a finite scalar brightness, or exactly three finite numeric RGB channels:

```text
[1.0-u, 0.0, u]
```

Integers and floating-point results are accepted. Brightness and RGB channels clamp to 0–1. A scalar multiplies the Color property's RGB and retains its alpha. An RGB array supplies its own color with alpha 1. This is a color source: it replaces the incoming attribute bank and `input` is always 0. Downstream blocks, fixture dimming, global dimming, blackout and output patching still apply normally.

Each LED gets a fresh script scope. Variables are floating-point numbers:

| Variable | Meaning |
| --- | --- |
| `pixel` | Zero-based LED index within this fixture. |
| `u` | Normalized LED index, 0 through 1; 0 on a one-LED fixture. |
| `x`, `y`, `z` | Fixture layout position, rather than the individual pixel's world position. |
| `index`, `count` | Zero-based fixture index and total fixture count. |
| `t`, `s` | The same engine clock in seconds. |
| `input` | 0, because this block is a source. |

Programs use the existing bounded Rhai environment and math helpers such as `Sin`, `Cos`, `Abs`, `Min`, `Max` and `If`. Code is compiled when the project changes and reused for evaluation. Invalid syntax rejects an edit atomically, preserving the previous scene, revision and history. Runtime failure, nonfinite output, invalid RGB shape/type or an exhausted execution budget discards the complete fixture result for this block and emits a diagnostic; other fixtures continue evaluating. A later block can still produce a replacement result.

The existing limits are 2,000 operations per LED evaluation, 16 call levels, expression depths 32/16, string length 4,096 and array/map sizes 128/64. Fixtures have at most 512 pixels. A looping script is bounded, but total work still scales with fixture and LED count; these limits do not establish a hard frame-time deadline. There is no file, network or module access through this script environment.

Native regression coverage includes unequal-length two-stage orange/blue sweeps, one-LED coordinates, context, scalar/color conversion, failure isolation, full-length universe spillover, dimming/blackout, ScenicScript and session/history roundtrips. `tests/pixel-script-browser.cjs` executes the browser/WASM worker directly with output disabled and checks gradient, sweep, persistence and failure semantics without a native engine server.
