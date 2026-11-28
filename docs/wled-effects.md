# Native WLED effects

Add **WLED** in Studio. Search effects by name or family in the inspector, then select **Apply effect**. The block renders one RGBA color per fixture pixel in ordinary Schéma banks. It works in native and browser builds with no companion renderer.

| Family | Effects |
| --- | --- |
| Brightness | Solid, Blink, Breath, Fade |
| Color cycle | Colorloop, Rainbow |
| Motion | Chase, Ripple, Running, Scan, Theater, Wipe |
| Sparkle | Twinkle |
| Simulation | Fire |
| Matrix | Plasma Rotozoom |
| Audio | Gravimeter |
| Resources | Image |
| Composition | Copy Segment |

The inspector shows the selected mode's controls. Property drivers and saved ranges apply to the active mode. Switching stores the outgoing properties and driver tree, restores any settings for the new mode, and starts new simulation state. The switch is a single undoable edit. Inactive authored settings travel in ScenicScript under `effect presets`, and in projects and bundles. Session checkpoints also store the active animation state.

**Palette** offers Color, Rainbow and Child stops where applicable. Choose Child stops to use the first color from each ordered input as a palette stop. With no input colors it uses the authored Color. Fire also has a generated black-to-red-to-yellow-to-white ramp. **Speed** uses a normalized range. Zero holds phase on the strip and plasma animations. Fire uses Speed to control its simulation step rate. **Intensity** means duty cycle in Blink, modulation depth in Breath and Running, density in Twinkle, and spark probability in Fire. A seeded Fire or Twinkle is isolated by fixture, layer and node.

## GIF playback and segment copies

**Image** looks up a GIF by the exact resource path stored in the project bundle, for example `images/loop.gif`. Set **Columns** to zero for strip playback across flattened GIF pixels. A positive columns value lays out a complete row-major target grid. Playback loops on engine time. Speed 0.5 plays the GIF at its encoded rate, with a 20 ms minimum frame delay. Blur mixes each pixel with its in-bounds orthogonal neighbors. Schéma uses nearest-neighbor sampling, honors GIF transparency and frame disposal, and caps each GIF at 1 MiB encoded, 4,096 source pixels, 512 frames and 524,288 decoded frame pixels. To assemble a bundle with a GIF, export the project bundle, add the named byte array under `resources`, then import that bundle with Studio's **Import portable bundle** command.

**Copy Segment** reads the first child with pixel colors. To read a fixture instead, fill in **Source fixture** with its stable ID. That path reads the previous published frame. **Source layer** zero selects its composite and positive values select layers numbered from one. Set **Source Columns** and **Columns** to describe complete source and destination grids. **Transpose** swaps the source axes on a grid. Areas beyond the source are transparent. Hue shift, Lighten and Brighten act on the copied color in HSV space. Use Matrix Order after the effect when the physical panel wiring differs from row-major order.

## Examples

- [Amber-blue chase](../examples/wled/amber-blue-chase.scnq.yaml) dims a child-stop palette chase.
- [Wave and twinkle](../examples/wled/wave-and-twinkle.scnq.yaml) blends a driven running wave with seeded sparkles.
- [Fire with driven cooling](../examples/wled/native-fire.scnq.yaml) uses fixed-step heat diffusion with a separate Cooling driver.
- [Serpentine panel](../examples/wled/native-panel.scnq.yaml) generates a row-major 17×9 Plasma Rotozoom bank and maps it into serpentine wiring.
- [Copy transpose](../examples/wled/native-copy.scnq.yaml) transposes a child bank on an eight-pixel fixture.
- [Layer blend](../examples/wled/native-layer-blend.scnq.yaml) combines Fire with an authored color branch.

## Mask a WLED source with a moving point

Load the [point emitter](../examples/wled/moving-point-emitter.scnq.yaml) on `fixture-2` and the [WLED mask stack](../examples/wled/moving-point-mask.scnq.yaml) on `fixture-1`. Arrange the strip's five pixels at world X positions −2, −1, 0, 1 and 2 metres, with Y and Z zero. Evaluate the emitter first for same-tick tracking. The example moves the center from X = −1 to X = 1 and uses a 0.75 m falloff.

**Point Distance** produces one grayscale sample per pixel from its transformed position. **Multiply** applies those samples to the color bank after the WLED effect runs. This changes where the effect is visible. The effect's internal parameters stay per segment, so multiplying an existing Fire bank leaves its spawn rate and cooling unchanged. A local spatial field can feed a future effect that explicitly supports it without running one whole simulation per pixel.

## Fidelity and next families

The native modes use independently authored Rust algorithms with recognizable WLED patterns. Wipe matches four normalized source-derived masks from the [v0.15.1 reference](wled-effect-coverage.md). Blink duty cycle, chase widths, color interpolation, timing, gamma and Fire's heat coefficients use Schéma's exposed controls. Firmware byte parity remains unverified for 16.0.1. The [216-ID release ledger](wled-16-coverage.md) records current native behavior and the remaining work. Image and Copy Segment adapt the upstream resource and segment roles to Schéma bundles and banks. GIF scaling, blur, playback timing, RGB color adjustment and fixture frame selection follow the rules above.

Fire advances bounded heat and RNG state at discrete engine-clock steps. More effects using decaying feedback, particles or evolving pixel buffers need their own bounded simulations and checkpoint tests. Gravimeter reads the selected Schéma audio slot and keeps a falling peak. With no input, it is dark. Further audio effects need stable spectrum and onset semantics. Plasma Rotozoom uses logical rows and columns with independent downstream Matrix Order wiring. Further 2D effects need their own geometry and simulation. Only implemented native modes appear in the selector. The [standalone renderer notes](wled-renderer-integration.md) describe the optional development reference.
