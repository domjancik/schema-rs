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

The inspector shows the selected mode's controls. Property drivers and saved ranges apply to the active mode. Switching stores the outgoing properties and driver tree, restores any settings for the new mode, and starts new simulation state. The switch is a single undoable edit. Inactive authored settings travel in ScenicScript under `effect presets`, and in projects and bundles. Session checkpoints also store the active animation state.

**Palette** offers Color, Rainbow and Child stops where applicable. Choose Child stops to use the first color from each ordered input as a palette stop. With no input colors it uses the authored Color. Fire also has a generated black-to-red-to-yellow-to-white ramp. **Speed** uses a normalized range and zero holds phase. Fire uses Speed to control its simulation step rate. **Intensity** means duty cycle in Blink, modulation depth in Breath and Running, density in Twinkle, and spark probability in Fire. A seeded Fire or Twinkle is isolated by fixture, layer and node.

## Examples

- [Amber-blue chase](../examples/wled/amber-blue-chase.scnq.yaml) dims a child-stop palette chase.
- [Wave and twinkle](../examples/wled/wave-and-twinkle.scnq.yaml) blends a driven running wave with seeded sparkles.
- [Fire with driven cooling](../examples/wled/native-fire.scnq.yaml) uses fixed-step heat diffusion with a separate Cooling driver.
- [Serpentine panel](../examples/wled/native-panel.scnq.yaml) generates a row-major 17×9 Plasma Rotozoom bank and maps it into serpentine wiring.
- [Layer blend](../examples/wled/native-layer-blend.scnq.yaml) combines Fire with an authored color branch.

## Fidelity and next families

The native modes use independently authored Rust algorithms with recognizable WLED patterns. Wipe matches four normalized source-derived masks from the [v0.15.1 reference](wled-effect-coverage.md). Blink duty cycle, chase widths, color interpolation, timing, gamma and Fire's heat coefficients use Schéma's exposed controls. Firmware byte parity outside the measured masks remains unverified.

Fire advances bounded heat and RNG state at discrete engine-clock steps. More effects using decaying feedback, particles or evolving pixel buffers need their own bounded simulations and checkpoint tests. Gravimeter reads the selected Schéma audio slot and keeps a falling peak. With no input, it is dark. Further audio effects need stable spectrum and onset semantics. Plasma Rotozoom uses logical rows and columns with independent downstream Matrix Order wiring. Further 2D effects need their own geometry and simulation. Only implemented native modes appear in the selector. The [standalone renderer notes](wled-renderer-integration.md) describe the optional development reference.
