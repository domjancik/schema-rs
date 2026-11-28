# WLED 16.0.1 in Schéma

Install the companion renderer to add the **WLED 16** group to Studio. It exposes all 216 official effect IDs from [WLED 16.0.1 at `29b389df1c1a`](https://github.com/wled/WLED/tree/29b389df1c1aaec6ff53aea742d17063b985906c). The runtime executes 214 through the source-derived C++ renderer and handles Image and Copy Segment through Schéma resource and layer adapters. Blocks output ordinary color banks and support property drivers, palette inputs, masks, blends and downstream pixel modifiers. Keys such as `Create.Color.Pixel.WLED16.66` use the published effect ID. The original five Schéma interpretations retain their existing names and behavior.

See the [16.0.1 coverage matrix](wled-16-coverage.md) for runtime implementation and verification per ID. The [v0.15.1 matrix](wled-effect-coverage.md) is historical. Releases differ in names and algorithms. For example, v0.15.1 assigns ID 77 to Meteor Smooth, while 16.0.1 uses that ID for Copy Segment. The WLED 16 blocks use only 16.0.1 semantics and IDs.

## Install the separate renderer

Build the companion from [esphome-wled-fx at `78361b97664e`](https://github.com/bharvey88/esphome-wled-fx/tree/78361b97664e5a308eb3278fd8296f83f4fe30be) with WASI SDK 29's clang++. Use the matching adapter from this revision of Schéma.

```sh
python scripts/wled-renderer/build.py --source /path/to/esphome-wled-fx \
  --clang /path/to/wasi-sdk/bin/clang++ --output /scratch/wled-renderer.wasm
PLAYWRIGHT_MODULE=/path/to/playwright \
  node scripts/wled-renderer/verify.cjs /scratch/wled-renderer.wasm
```

- **Native.** Set `SCHEMA_WLED_RENDERER_WASM` to the local companion path before launching the normal Schéma executable. Open an isolated, output-disabled project to preview.
- **Browser.** Build the ordinary browser site and place `wled-renderer.wasm` and `wled-renderer.LICENSE.txt` beside `browser-worker.mjs` in an isolated site root. The worker loads this optional companion from the same origin before opening a project. A 404 leaves the regular Schéma catalog available.
- **Projects.** Install a matching renderer on each host before opening a WLED 16 project. Project bundles and session files carry authored content and assets. The renderer is installed independently. Runtime checkpoints are tied to the exact companion binary by SHA-256.

The adapter is GPLv3. Its C++ dependency derives from WLED's EUPL-licensed sources and uses GPLv3 distribution under the compatibility clause, preserving the upstream notices. The builder preserves its full license beside the output. Keep the same pinned sources, adapter and build instructions available with a distributed companion. The ordinary Schéma release contains the Rust host and no companion binary, WLED palette data or WLED font assets. Review individual gradient, font and combined-distribution terms before publishing a companion release. [Renderer license](https://github.com/bharvey88/esphome-wled-fx/blob/78361b97664e5a308eb3278fd8296f83f4fe30be/LICENSE) · [Official EUPL text](https://eur-lex.europa.eu/eli/dec_impl/2017/863/oj/eng)

## Author effects

The block picker groups and searches by name, ID and supported geometry. Controls and defaults come from renderer metadata, including all 72 stock palette choices, labeled sliders and checkboxes. Numeric sliders use 0–1 and are converted to WLED's byte ranges, including the five-bit Custom 3 field. Up to three ordered child color banks can set primary, secondary and accent colors. Schéma carries RGB plus alpha through composition and folds any generated white component into RGB. Physical RGBW channel and gamma parity remain outside this implementation.

- [Fire with a cooling driver](../examples/wled/firmware-fire.scnq.yaml) uses Fire 2012 and a stored speed mapping.
- [Scrolling matrix text](../examples/wled/firmware-matrix.scnq.yaml) uses a 17×9 row-major matrix. Remove or change **Pixel Matrix Order** if the physical wiring follows another layout.
- [Copy a color bank](../examples/wled/firmware-copy.scnq.yaml) copies a current-frame child through the firmware color-adjustment routine.

For **Image**, add a GIF to the exported project bundle's `resources` object as a byte array under its relative filename. Import the bundle, choose the Image block and enter that filename in **Image**. GIFs support disposal, transparency over black, a playback speed control and the firmware blur routine. The decoder is bounded to 1 MiB of compressed input, 4,096 source pixels, 512 frames, and 524,288 decoded pixels per clip. Schéma samples decoded frames on its engine clock, repeats the clip, and uses nearest-neighbor resizing. These are portable playback semantics. Firmware's internal filesystem and scaling edge cases may differ.

For **Copy Segment**, leave **Fixture** blank and attach a color-producing child for a current-frame source. An explicit fixture chooses its preceding published frame. **Source Layer** selects which layer to read, and **Full stack (last frame)** selects its composite bank. Use **Source Columns** for row-major matrix sources and **Columns** for a matrix destination. A 2D-to-1D copy takes the first row or, with **Transpose**, the first column. The source and destination use Schéma fixture/layer identity instead of firmware segment numbers.

For audio effects, **Audio slot** = −1 uses WLED's simulation. A nonnegative slot consumes injected Schéma audio analysis, and an absent frame reports a diagnostic. For WLED GEQ behavior, supply normalized preanalyzed bands with no PCM samples in the event. Schéma's generic PCM analyzer produces 16 adjacent DFT bins and differs from WLED's microphone pipeline. FFT front-end parity and device AGC calibration remain open.

## What was verified

The companion exposes 223 registry entries. 214 names match the official 216 IDs and nine names are outside the target catalog. Image and Copy Segment have native resource and composition tests. Every renderer-backed ID was smoke-tested inside Schéma on supported 31-pixel strips or 17×9 matrices through three ticks. The source-derived frame comparisons cover Solid RGB and four 23 ms Blink samples. Other renderer-backed entries are compiled source reuse with geometry smoke coverage. Per-effect firmware frame parity, long-run timing and device-specific output remain unverified.

The renderer runs inside Wasmi with no host imports, a 1 MiB memory limit and a per-frame fuel limit. Its time source is Schéma's clock at a fixed 23 ms step. Renderer instances are isolated by fixture, layer and node, with bounded memory deltas stored in sessions. Native and real Chrome tests cover seeded checkpoint replay, live palette edits, audio input, row-major matrix output, Copy Segment and GIF bundle restores. Recent activity was tested on isolated, output-disabled hosts.
