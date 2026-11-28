# WLED-inspired pixel effects

For the full versioned WLED 16.0.1 catalog and companion installation, see [WLED 16.0.1 in Schéma](wled-renderer-integration.md). This guide covers the five standalone interpretations.

In Studio, search the block picker for **WLED**. Each block creates an RGBA color for every LED in the current strip and can feed the same modifiers, masks, blends and higher-layer inputs as any other Schéma color source. The blocks run locally in the native engine and the browser engine.

| Block | Controls |
| --- | --- |
| WLED Breath | Pulses the strip together. **Intensity** controls how far the pulse dips toward the background. |
| WLED Running | Moves a smooth wave along the strip. **Width** goes from four short waves to one long wave. **Intensity** controls contrast. |
| WLED Wipe | Fills from the first LED and then clears in the same direction. **Softness** is the width of the feathered edge as a fraction of the strip. |
| WLED Chase | Moves one lit band around the strip. **Width** is a fraction of the strip with a minimum of one LED. |
| WLED Twinkle | Staggers per-LED pulses. **Intensity** controls the fraction of pulse opportunities that light up. **Seed** selects a repeatable variation. |

All five blocks share **Speed**, **Color**, **Background** and **Palette**. Speed zero holds phase and speed one plays four cycles per second. Use property drivers and saved endpoint ranges to modulate the controls. Phase is continuous when Speed changes. Drivers follow Schéma's usual owner-before-driver update order.

Palette accepts **Color** (0), **Rainbow** (1) or **Child stops** (2). Color uses the authored foreground. Rainbow samples Schéma's HSV wheel along the strip. Child stops samples the first color from each color-producing input in order and linearly interpolates between them. With no usable stops it falls back to Color. Insert color sources under the effect, then reorder the sources to edit the palette. ScenicScript accepts `#RRGGBBAA` for Color and Background, including a transparent background for alpha-aware composition. A single LED samples the first stop. Fixture reversal flips the rendered strip. For independently animated zones, author separate fixtures or compose the strip in Schéma with pixel blocks and layers.

## Examples

Choose a fixture in an output-disabled project, select its bottom layer and use **Import YAML**.

- [Amber-to-blue chase](../examples/wled/amber-blue-chase.scnq.yaml) builds a three-stop palette from child blocks, then dims the resulting moving band with a regular color modifier.
- [Rainbow wave with sparks](../examples/wled/wave-and-twinkle.scnq.yaml) blends two native banks. An LFO changes the wave's contrast through saved Intensity endpoints. The second branch has a seeded Twinkle.

The scenes use ScenicScript and travel with the project or bundle. A saved session also keeps the currently running phase and authored undo/redo history. Undo and redo restore authored edits under Schéma's normal runtime reset rules. Twinkle addresses randomness by fixture, layer, node, seed, pixel and cycle. At a constant rate, sampling extra frames between two clock times leaves the later frame unchanged. Speed modulation follows engine input sampling.

## Upstream reference and fidelity

Reference revision [WLED v0.15.1 at 4f3992b](https://github.com/wled/WLED/commit/4f3992b4dc57c888b53d9576c894a278e03e4cfc). Credit for the original effects goes to Christian Schwinne, Harm Aldick and WLED's contributors. Schéma uses independently authored Rust algorithms for these visual patterns. No firmware code, lookup tables or palette assets are included. WLED distributes its source under [EUPL-1.2 or later](https://github.com/wled/WLED/blob/4f3992b4dc57c888b53d9576c894a278e03e4cfc/LICENSE). The Schéma implementation uses the repository's MIT license.

The firmware uses segment-local controls, typically 8-bit Speed and Intensity plus effect-specific custom sliders and toggles. Effects can use millisecond time, step and call counts, auxiliary state, and persistent pixel or particle buffers. Palette lookup can select segment colors or firmware palettes, map or wrap the indices, and apply brightness or gamma. The reference logic is in [effect implementations and registration](https://github.com/wled/WLED/blob/4f3992b4dc57c888b53d9576c894a278e03e4cfc/wled00/FX.cpp), [segment and palette implementation](https://github.com/wled/WLED/blob/4f3992b4dc57c888b53d9576c894a278e03e4cfc/wled00/FX_fcn.cpp), and [segment fields and effect IDs](https://github.com/wled/WLED/blob/4f3992b4dc57c888b53d9576c894a278e03e4cfc/wled00/FX.h).

For Wipe, source-derived reference frames at normalized phases 0, ¼, ½ and ¾ for four pixels have foreground masks `0000`, `1100`, `1111`, `0011` (upstream speed 254, intensity 0, times 0, 225, 450 and 675 ms). Schéma's hard-edge Wipe regression matches those masks when sampled at the same normalized phases. Firmware timing and edge math differ between those samples. A one-LED Schéma Wipe still cycles. The other four effects are visual interpretations. Breath and Running use normalized cosine waves, Chase uses one palette band, and Twinkle uses independent pulse envelopes in place of framebuffer decay. Preset and segment JSON, firmware palette IDs, RGBW behavior, firmware transitions and byte-for-byte output are outside this implementation.

## Effect coverage

See the [per-effect matrix](wled-effect-coverage.md) for exact IDs, names, evidence and remaining dependencies. The [renderer integration notes](wled-renderer-integration.md) describe source reuse and matrix wiring. The following groups summarize the same 180 registrations. Seven reserved gaps (53, 142, 151, 161, 169–171) have no effect registration.

| Disposition | WLED IDs | Schéma support |
| --- | --- | --- |
| Native Schéma interpretations | 2–3, 15, 17, 28 | Breath, Wipe, Running, Twinkle, and Chase. |
| Reuse existing blocks | 0–1, 8–9, 12, 23, 34, 56, 65, 83–84, 98 | Use Color for Solid, Pixel Rainbow with a Position driver for Rainbow/Rainbow Cycle, LFO/Crossfade for Blink/Fade/Tricolor Fade, Strobe for Strobe, and Pixel Segment or ordered stops plus a stationary full-width Chase for palette and stripe patterns. For Percent, use a bounded Script.Pixel threshold over its normalized position. |
| Deferred: wipe, scanner, or chase variants | 4, 6, 10–11, 13–14, 16, 21–22, 24–26, 29–33, 35–37, 40, 47, 50, 52, 54–55, 57–58, 60, 62, 78, 82, 85–86, 92–94, 100, 104–105, 108, 111 | Require alternate paths, repeated heads, timed gates, or multi-color envelopes beyond the five controls. |
| Deferred: evolving pixels and particles | 5, 7, 18–20, 27, 38–39, 41–45, 48–49, 51, 59, 61, 64, 66, 74, 76–77, 79–81, 87–91, 95–96, 99, 102–103, 106, 112, 116–117 | Require their own event schedule, pixel feedback, or particle state. Each needs an explicit update model and replay tests. |
| Deferred: procedural palettes and waves | 46, 63, 67–73, 75, 97, 101, 107, 109–110, 113, 115 | Require distinct multi-oscillator shapes, procedural noise or palette motion and blending. |
| Deferred: 1D audio or audio-family | 128–138, 140–141, 143–145, 147–148, 155–159, 163, 179, 184–185 | Require the corresponding WLED audio/simulation or auxiliary modulation inputs and effect-specific timing. |
| Deferred: matrix | 114, 118–127, 139, 146, 149–150, 152–154, 160, 162, 164–168, 172–178, 180–183, 186 | Require a 2D segment mapping and, where applicable, audio or framebuffer simulation. |

To add another interpretation, define a separate node when its controls or state model differ. Reuse the palette mapping and engine-clock phase where they fit. Stateful simulations need an explicit update step, bounded state, and replay and session tests before registration.
