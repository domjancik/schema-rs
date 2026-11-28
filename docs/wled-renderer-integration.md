# WLED renderer integration

Schéma's original WLED-inspired blocks remain separate from the firmware-derived renderer. The [v0.15.1 coverage matrix](wled-effect-coverage.md) lists all 180 registrations with their upstream ID, display name, implementation and evidence. The later renderer under investigation uses WLED v16.0.1. IDs in saved stacks must include their WLED revision. Registry positions in the renderer are local lookup results.

## Source reuse

The C++ candidate is [esphome-wled-fx at 78361b97664e](https://github.com/bharvey88/esphome-wled-fx/tree/78361b97664e5a308eb3278fd8296f83f4fe30be). Its effect bodies, palettes, segment code, particle system and audio core derive from WLED v16.0.1. The project distributes the port under GPLv3 and retains the upstream EUPL notices in its sources. It reports 214 of 216 WLED effects and nine MoonModules effects. The separate adapter build uses a checkout of that project and keeps its sources and license intact. This repository's regular native and browser releases contain neither the derived renderer nor its palette or font data. Review the combined distribution and individual palette/font provenance before shipping a combined artifact. See the [renderer license](https://github.com/bharvey88/esphome-wled-fx/blob/78361b97664e5a308eb3278fd8296f83f4fe30be/LICENSE) and the [official EUPL text](https://eur-lex.europa.eu/eli/dec_impl/2017/863/oj/eng).

The [TypeScript candidate at 8685b2829573](https://github.com/wiillownet/wled-fx-sim/tree/8685b28295735dabedb3f4f3286da3145b07e335) targets WLED v16.0.0 and explicitly aims for perceptual fidelity. Its public API resets parameters with scratch state, uses built-in simulated audio and provides no checkpoint operation. It is useful as a second visual reference.

## Adapter evidence and scope

The standalone C++ adapter renders to a row-major packed color buffer. It receives an explicit millisecond clock, seed, authored controls, colors and optional audio analysis without host filesystem, network or clock imports. Node and Chrome tests exercise metadata, seeded fixture isolation, exact continuation from a checkpoint, a palette edit, animated matrix text, and the difference between silence and an injected audio level. The C++ project's own behavior and audio-core tests also passed on Linux. A short mixed-geometry sweep still reported black Strobe, Strobe Rainbow and Tetrix runs at 17×9. The test shows the need for per-effect geometry and timing oracles. This evidence is adapter-level and does not establish parity against the firmware.

The separately built module currently exposes 223 registry entries (167 runnable on strips, 64 runnable on matrices, including eight overlaps). Registry enumeration establishes availability in the candidate and does not change Schéma's five shipped interpretations. The module's guest checkpoint was 128 KiB in the Fire 2012 test. Store one isolated state per node, including RNG, palette, audio scratch and framebuffer, and bind checkpoints to a specific binary identity. The Rust host still needs fuel and memory limits, an explicit restore format, and confirmation across stateful effect families. Gradient assets need provenance checks before distribution.

## Matrix wiring and audio

**Pixel Matrix Order** accepts a row-major color bank and emits physical wiring order in four layouts: rows, serpentine rows, columns and serpentine columns. All four start at the top left. The number of colors must divide evenly by Columns. A mismatched width returns black with a diagnostic. The modifier leaves fixture positions and DMX patching in physical order. This lets the renderer work in geometric row-major coordinates while normal Schéma blocks handle the final wiring.

Schéma's audio input already accepts PCM, level, peak, pitch, recent beats and spectral bands. Its default PCM analyzer produces 16 adjacent DFT bins whose frequency spacing depends on the submitted sample block. WLED's effects expect defined GEQ bands, smoothed and raw volume, a dominant-frequency measurement and a peak event. Use the candidate PCM processor or an explicit analyzed WLED input contract before labeling these effects live audio-reactive. The adapter already accepts the needed fields. Per-node audio writes such as `bin_num` and `max_vol` must stay inside each renderer instance.

Matching the adapter by display name against the [v16.0.1 registrations](https://github.com/wled/WLED/tree/29b389df1c1aaec6ff53aea742d17063b985906c/wled00) finds 214 of the 216 official IDs. The missing IDs are Image (53) and Copy Segment (77). Image requires a texture/file adapter and a pixel decoder. Copy Segment requires named segment/zone references and defined read order across layers. The current candidate has one canvas per engine. These are specific missing paths even after the remaining strip and matrix library is integrated.

## Reproduce the standalone test

Use the pinned renderer checkout and WASI SDK 29's clang++. Build outside the released Schéma assets.

```sh
python scripts/wled-renderer/build.py --source /path/to/esphome-wled-fx \
  --clang /path/to/wasi-sdk/bin/clang++ --output /scratch/wled-renderer.wasm
PLAYWRIGHT_MODULE=/path/to/playwright \
  node scripts/wled-renderer/verify.cjs /scratch/wled-renderer.wasm
```

The adapter build writes its GPLv3 license beside the Wasm result. It uses the renderer checkout directly, which contains the upstream credit and EUPL notices. The Wasm artifact is reproducible from the retained source, bridge and compiler command.
