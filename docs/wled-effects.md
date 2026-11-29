# WLED Effect

Install the separate WLED Effect package for your native host or open a browser Studio with the package enabled. Add **WLED**, search by effect or family, and select **Apply effect**. The block's ScenicScript name is `Create.Color.Pixel.WLED`. Each frame produces one color per fixture pixel. Use the result as an ordinary input to modifiers, masks, blends, and layers.

The inspector shows the active effect's controls. Switch effects to save the outgoing settings and drivers as a profile. Switching back restores those settings and starts the new simulation. Undo restores authored profiles. Session checkpoints retain the running instance, independent across fixtures, layers and nodes.

Choose **Child stops** to sample ordered child colors as a palette. Other choices include named gradients and **Effect default**, which follows the effect's palette where shipped. Most controls in ScenicScript use the keys `Speed`, `Intensity`, `Custom 1–3`, and `Option 1–3`. The inspector shows their names for the selected effect. A nonzero **Columns** sets the matrix width, dividing the fixture's pixel count into full rows. Use **Matrix Order** downstream for wiring layout. **Audio slot** selects a Schéma audio input for reactive effects.

The catalog covers 214 effects from WLED 16.0.1, including strip and matrix particle systems and audio-reactive modes. Image and Copy Segment are deferred. For fixture-layer copying, use Create.Copycat.

## Install on a native host

Download the [separate WLED Effect package](https://schema-s.vercel.app/plugins/wled/wled-effect.zip) and extract it. Choose the runner from the matching operating system and architecture folder. Add the runner to the arguments used to start Schéma with `--pixel-runner wled=/absolute/path/to/schema-wled-effect-runner` (use the `.exe` runner on Windows). Place the separately supplied `plugin.json` at `<project>/plugins/wled/plugin.json` and use **Components → Load package** with the folder name `wled`. For operator setup and runtime limits, see [Pixel extensions](plugins.md#executable-pixel-provider-prototype).

In the hosted [browser Studio](https://schema-s.vercel.app/app), the approved module and manifest load automatically inside the engine Worker.

## Examples

- [Amber-blue chase](../examples/wled/amber-blue-chase.scnq.yaml) dims a chase sourced from child palette colors.
- [Wave and twinkle](../examples/wled/wave-and-twinkle.scnq.yaml) blends a driven running effect with seeded sparkles.
- [Fire 2012 with driven cooling](../examples/wled/native-fire.scnq.yaml) drives the Cooling control through its ScenicScript key, Speed.
- [Serpentine panel](../examples/wled/native-panel.scnq.yaml) maps a 17×9 Rotozoomer color bank into serpentine wiring.
- [Scrolling Text panel](../examples/wled/scrolling-text.scnq.yaml) draws three-letter text on a 28×9 matrix. Scrolling Text accepts up to 64 printable ASCII characters, three bundled fonts and an authored clock start. For example, `#DATE0 #TIME0` advances from that start on the engine clock.
- [Layer blend](../examples/wled/native-layer-blend.scnq.yaml) combines Fire 2012 with a color branch.

### Mask the output with a moving point

Load the [point emitter](../examples/wled/moving-point-emitter.scnq.yaml) on `fixture-2`. Load the [WLED mask stack](../examples/wled/moving-point-mask.scnq.yaml) on `fixture-1`. Arrange the strip's five pixels at world X positions −2, −1, 0, 1 and 2 metres, with Y and Z zero. Evaluate the emitter first for same-tick tracking. The example moves the center from X = −1 to X = 1 and uses a 0.75 m falloff.

Point Distance produces one grayscale sample per pixel from its transformed position. Multiply applies those samples to the rendered bank. Fire's spawn and cooling still use its own controls.

## Distribution and reference

The WLED plugin runs as a separate native process or as its own WASM module in the browser Worker. Schéma core retains its MIT license. The plugin package includes source and its EUPL-1.2+ license and third-party notices. Its coverage ledger records reference frame comparisons against WLED 16.0.1 and identifies palette, input and geometry differences. The standalone renderer described in [the development notes](wled-renderer-integration.md) is used for comparisons.
