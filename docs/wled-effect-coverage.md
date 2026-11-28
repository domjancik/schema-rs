# WLED v0.15.1 effect coverage

The baseline is WLED [v0.15.1, commit `4f3992b4dc57`](https://github.com/wled/WLED/commit/4f3992b4dc57c888b53d9576c894a278e03e4cfc). The list below joins the registrations and metadata in [FX.cpp](https://github.com/wled/WLED/blob/4f3992b4dc57c888b53d9576c894a278e03e4cfc/wled00/FX.cpp) with the numeric definitions in [FX.h](https://github.com/wled/WLED/blob/4f3992b4dc57c888b53d9576c894a278e03e4cfc/wled00/FX.h). Reserved IDs 53, 142, 151, 161 and 169–171 have no registration.

The table records the initial investigation of five interpretations and twelve graph analogues. See the [current native mode list](wled-effects.md) for implemented modes. There are zero verified full ports against this baseline. Wipe has four matching masks at normalized phase samples. An analogue or a successful run in a separate renderer keeps its individual entry open for exact port validation. The dependency column records what to verify or implement for each row before claiming coverage.

| ID | WLED name | Registered function | Schéma status | Upstream comparison | Remaining dependencies |
| ---: | --- | --- | --- | --- | --- |
| 0 | Solid | `mode_static` | Graph analogue Color (RGB) | — | Firmware primary-color and RGBW semantics |
| 1 | Blink | `mode_blink` | Graph analogue LFO and Crossfade | — | Board timing and RGB / gamma |
| 2 | Breathe | `mode_breath` | Interpretation WLED Breath | — | Palette, phase and special effect controls |
| 3 | Wipe | `mode_color_wipe` | Interpretation WLED Wipe | Four normalized foreground masks | Palette, phase and special effect controls |
| 4 | Wipe Random | `mode_color_wipe_random` | Open | — | RGBW / transitions / segment selection |
| 5 | Random Colors | `mode_random_color` | Open | — | RGBW / transitions / segment selection |
| 6 | Sweep | `mode_color_sweep` | Open | — | RGBW / transitions / segment selection |
| 7 | Dynamic | `mode_dynamic` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 8 | Colorloop | `mode_rainbow` | Graph analogue Driven hue | — | Palette and explicit effect controls |
| 9 | Rainbow | `mode_rainbow_cycle` | Graph analogue Pixel Rainbow | — | Palette and explicit effect controls |
| 10 | Scan | `mode_scan` | Open | — | RGBW / transitions / segment selection |
| 11 | Scan Dual | `mode_dual_scan` | Open | — | RGBW / transitions / segment selection |
| 12 | Fade | `mode_fade` | Graph analogue LFO and Crossfade | — | Board timing and RGB / gamma |
| 13 | Theater | `mode_theater_chase` | Open | — | RGBW / transitions / segment selection |
| 14 | Theater Rainbow | `mode_theater_chase_rainbow` | Open | — | RGBW / transitions / segment selection |
| 15 | Running | `mode_running_lights` | Interpretation WLED Running | — | Palette, phase and special effect controls |
| 16 | Saw | `mode_saw` | Open | — | RGBW / transitions / segment selection |
| 17 | Twinkle | `mode_twinkle` | Interpretation WLED Twinkle | — | Palette, phase and special effect controls |
| 18 | Dissolve | `mode_dissolve` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 19 | Dissolve Rnd | `mode_dissolve_random` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 20 | Sparkle | `mode_sparkle` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 21 | Sparkle Dark | `mode_flash_sparkle` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 22 | Sparkle+ | `mode_hyper_sparkle` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 23 | Strobe | `mode_strobe` | Graph analogue Strobe | — | Board timing and RGB / gamma |
| 24 | Strobe Rainbow | `mode_strobe_rainbow` | Open | — | Board timing and RGB / gamma |
| 25 | Strobe Mega | `mode_multi_strobe` | Open | — | Board timing and RGB / gamma |
| 26 | Blink Rainbow | `mode_blink_rainbow` | Open | — | Board timing and RGB / gamma |
| 27 | Android | `mode_android` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 28 | Chase | `mode_chase_color` | Interpretation WLED Chase | — | Palette, phase and special effect controls |
| 29 | Chase Random | `mode_chase_random` | Open | — | RGBW / transitions / segment selection |
| 30 | Chase Rainbow | `mode_chase_rainbow` | Open | — | RGBW / transitions / segment selection |
| 31 | Chase Flash | `mode_chase_flash` | Open | — | RGBW / transitions / segment selection |
| 32 | Chase Flash Rnd | `mode_chase_flash_random` | Open | — | RGBW / transitions / segment selection |
| 33 | Rainbow Runner | `mode_chase_rainbow_white` | Open | — | RGBW / transitions / segment selection |
| 34 | Colorful | `mode_colorful` | Graph analogue Pixel Segment | — | Palette and explicit effect controls |
| 35 | Traffic Light | `mode_traffic_light` | Open | — | RGBW / transitions / segment selection |
| 36 | Sweep Random | `mode_color_sweep_random` | Open | — | RGBW / transitions / segment selection |
| 37 | Chase 2 | `mode_running_color` | Open | — | RGBW / transitions / segment selection |
| 38 | Aurora | `mode_aurora` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 39 | Stream | `mode_running_random` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 40 | Scanner | `mode_larson_scanner` | Open | — | RGBW / transitions / segment selection |
| 41 | Lighthouse | `mode_comet` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 42 | Fireworks | `mode_fireworks` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 43 | Rain | `mode_rain` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 44 | Tetrix | `mode_tetrix` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 45 | Fire Flicker | `mode_fire_flicker` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 46 | Gradient | `mode_gradient` | Open | — | Palette and explicit effect controls |
| 47 | Loading | `mode_loading` | Open | — | RGBW / transitions / segment selection |
| 48 | Rolling Balls | `rolling_balls` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 49 | Fairy | `mode_fairy` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 50 | Two Dots | `mode_two_dots` | Open | — | RGBW / transitions / segment selection |
| 51 | Fairytwinkle | `mode_fairytwinkle` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 52 | Running Dual | `mode_running_dual` | Open | — | RGBW / transitions / segment selection |
| 54 | Chase 3 | `mode_tricolor_chase` | Open | — | RGBW / transitions / segment selection |
| 55 | Tri Wipe | `mode_tricolor_wipe` | Open | — | RGBW / transitions / segment selection |
| 56 | Tri Fade | `mode_tricolor_fade` | Graph analogue Crossfade | — | RGBW / transitions / segment selection |
| 57 | Lightning | `mode_lightning` | Open | — | Board timing and RGB / gamma |
| 58 | ICU | `mode_icu` | Open | — | RGBW / transitions / segment selection |
| 59 | Multi Comet | `mode_multi_comet` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 60 | Scanner Dual | `mode_dual_larson_scanner` | Open | — | RGBW / transitions / segment selection |
| 61 | Stream 2 | `mode_random_chase` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 62 | Oscillate | `mode_oscillate` | Open | — | RGBW / transitions / segment selection |
| 63 | Pride 2015 | `mode_pride_2015` | Open | — | Palette and explicit effect controls |
| 64 | Juggle | `mode_juggle` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 65 | Palette | `mode_palette` | Graph analogue Child stops | — | Palette and explicit effect controls |
| 66 | Fire 2012 | `mode_fire_2012` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 67 | Colorwaves | `mode_colorwaves` | Open | — | Palette and explicit effect controls |
| 68 | Bpm | `mode_bpm` | Open | — | Palette and explicit effect controls |
| 69 | Fill Noise | `mode_fillnoise8` | Open | — | Palette and explicit effect controls |
| 70 | Noise 1 | `mode_noise16_1` | Open | — | Palette and explicit effect controls |
| 71 | Noise 2 | `mode_noise16_2` | Open | — | Palette and explicit effect controls |
| 72 | Noise 3 | `mode_noise16_3` | Open | — | Palette and explicit effect controls |
| 73 | Noise 4 | `mode_noise16_4` | Open | — | Palette and explicit effect controls |
| 74 | Colortwinkles | `mode_colortwinkle` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 75 | Lake | `mode_lake` | Open | — | Palette and explicit effect controls |
| 76 | Meteor | `mode_meteor` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 77 | Meteor Smooth | `mode_meteor_smooth` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 78 | Railway | `mode_railway` | Open | — | Board timing and RGB / gamma |
| 79 | Ripple | `mode_ripple` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 80 | Twinklefox | `mode_twinklefox` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 81 | Twinklecat | `mode_twinklecat` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 82 | Halloween Eyes | `mode_halloween_eyes` | Open | — | RGBW / transitions / segment selection |
| 83 | Solid Pattern | `mode_static_pattern` | Graph analogue Pixel Segment | — | Palette and explicit effect controls |
| 84 | Solid Pattern Tri | `mode_tri_static_pattern` | Graph analogue Pixel Segment | — | Palette and explicit effect controls |
| 85 | Spots | `mode_spots` | Open | — | RGBW / transitions / segment selection |
| 86 | Spots Fade | `mode_spots_fade` | Open | — | RGBW / transitions / segment selection |
| 87 | Glitter | `mode_glitter` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 88 | Candle | `mode_candle` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 89 | Fireworks Starburst | `mode_starburst` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 90 | Fireworks 1D | `mode_exploding_fireworks` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 91 | Bouncing Balls | `mode_bouncing_balls` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 92 | Sinelon | `mode_sinelon` | Open | — | RGBW / transitions / segment selection |
| 93 | Sinelon Dual | `mode_sinelon_dual` | Open | — | RGBW / transitions / segment selection |
| 94 | Sinelon Rainbow | `mode_sinelon_rainbow` | Open | — | RGBW / transitions / segment selection |
| 95 | Popcorn | `mode_popcorn` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 96 | Drip | `mode_drip` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 97 | Plasma | `mode_plasma` | Open | — | Palette and explicit effect controls |
| 98 | Percent | `mode_percent` | Graph analogue Script.Pixel threshold | — | RGBW / transitions / segment selection |
| 99 | Ripple Rainbow | `mode_ripple_rainbow` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 100 | Heartbeat | `mode_heartbeat` | Open | — | Board timing and RGB / gamma |
| 101 | Pacifica | `mode_pacifica` | Open | — | Palette and explicit effect controls |
| 102 | Candle Multi | `mode_candle_multi` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 103 | Solid Glitter | `mode_solid_glitter` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 104 | Sunrise | `mode_sunrise` | Open | — | Palette and explicit effect controls |
| 105 | Phased | `mode_phased` | Open | — | Palette and explicit effect controls |
| 106 | Twinkleup | `mode_twinkleup` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 107 | Noise Pal | `mode_noisepal` | Open | — | Palette and explicit effect controls |
| 108 | Sine | `mode_sinewave` | Open | — | Palette and explicit effect controls |
| 109 | Phased Noise | `mode_phased_noise` | Open | — | Palette and explicit effect controls |
| 110 | Flow | `mode_flow` | Open | — | Palette and explicit effect controls |
| 111 | Chunchun | `mode_chunchun` | Open | — | RGBW / transitions / segment selection |
| 112 | Dancing Shadows | `mode_dancing_shadows` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 113 | Washing Machine | `mode_washing_machine` | Open | — | Palette and explicit effect controls |
| 114 | Rotozoomer | `mode_2Dplasmarotozoom` | Open | — | 2D topology and renderer state |
| 115 | Blends | `mode_blends` | Open | — | Palette and explicit effect controls |
| 116 | TV Simulator | `mode_tv_simulator` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 117 | Dynamic Smooth | `mode_dynamic_smooth` | Open | — | Stateful segment scratch, frame scheduling, RNG |
| 118 | Spaceships | `mode_2Dspaceships` | Open | — | 2D topology and renderer state |
| 119 | Crazy Bees | `mode_2Dcrazybees` | Open | — | 2D topology and renderer state |
| 120 | Ghost Rider | `mode_2Dghostrider` | Open | — | 2D topology and renderer state |
| 121 | Blobs | `mode_2Dfloatingblobs` | Open | — | 2D topology and renderer state |
| 122 | Scrolling Text | `mode_2Dscrollingtext` | Open | — | 2D topology and text/font source |
| 123 | Drift Rose | `mode_2Ddriftrose` | Open | — | 2D topology and renderer state |
| 124 | Distortion Waves | `mode_2Ddistortionwaves` | Open | — | 2D topology and renderer state |
| 125 | Soap | `mode_2Dsoap` | Open | — | 2D topology and renderer state |
| 126 | Octopus | `mode_2Doctopus` | Open | — | 2D topology and renderer state |
| 127 | Waving Cell | `mode_2Dwavingcell` | Open | — | 2D topology and renderer state |
| 128 | Pixels | `mode_pixels` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 129 | Pixelwave | `mode_pixelwave` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 130 | Juggles | `mode_juggles` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 131 | Matripix | `mode_matripix` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 132 | Gravimeter | `mode_gravimeter` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 133 | Plasmoid | `mode_plasmoid` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 134 | Puddles | `mode_puddles` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 135 | Midnoise | `mode_midnoise` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 136 | Noisemeter | `mode_noisemeter` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 137 | Freqwave | `mode_freqwave` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 138 | Freqmatrix | `mode_freqmatrix` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 139 | GEQ | `mode_2DGEQ` | Open | — | 2D topology and GEQ / volume / peak frames |
| 140 | Waterfall | `mode_waterfall` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 141 | Freqpixels | `mode_freqpixels` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 143 | Noisefire | `mode_noisefire` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 144 | Puddlepeak | `mode_puddlepeak` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 145 | Noisemove | `mode_noisemove` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 146 | Noise2D | `mode_2Dnoise` | Open | — | 2D topology and renderer state |
| 147 | Perlin Move | `mode_perlinmove` | Open | — | Palette and effect-specific sliders |
| 148 | Ripple Peak | `mode_ripplepeak` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 149 | Firenoise | `mode_2Dfirenoise` | Open | — | 2D topology and renderer state |
| 150 | Squared Swirl | `mode_2Dsquaredswirl` | Open | — | 2D topology and renderer state |
| 152 | DNA | `mode_2Ddna` | Open | — | 2D topology and renderer state |
| 153 | Matrix | `mode_2Dmatrix` | Open | — | 2D topology and renderer state |
| 154 | Metaballs | `mode_2Dmetaballs` | Open | — | 2D topology and renderer state |
| 155 | Freqmap | `mode_freqmap` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 156 | Gravcenter | `mode_gravcenter` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 157 | Gravcentric | `mode_gravcentric` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 158 | Gravfreq | `mode_gravfreq` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 159 | DJ Light | `mode_DJLight` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 160 | Funky Plank | `mode_2DFunkyPlank` | Open | — | 2D topology and GEQ / volume / peak frames |
| 162 | Pulser | `mode_2DPulser` | Open | — | 2D topology and renderer state |
| 163 | Blurz | `mode_blurz` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 164 | Drift | `mode_2DDrift` | Open | — | 2D topology and renderer state |
| 165 | Waverly | `mode_2DWaverly` | Open | — | 2D topology and GEQ / volume / peak frames |
| 166 | Sun Radiation | `mode_2DSunradiation` | Open | — | 2D topology and renderer state |
| 167 | Colored Bursts | `mode_2DColoredBursts` | Open | — | 2D topology and renderer state |
| 168 | Julia | `mode_2DJulia` | Open | — | 2D topology and renderer state |
| 172 | Game Of Life | `mode_2Dgameoflife` | Open | — | 2D topology and renderer state |
| 173 | Tartan | `mode_2Dtartan` | Open | — | 2D topology and renderer state |
| 174 | Polar Lights | `mode_2DPolarLights` | Open | — | 2D topology and renderer state |
| 175 | Swirl | `mode_2DSwirl` | Open | — | 2D topology and GEQ / volume / peak frames |
| 176 | Lissajous | `mode_2DLissajous` | Open | — | 2D topology and renderer state |
| 177 | Frizzles | `mode_2DFrizzles` | Open | — | 2D topology and renderer state |
| 178 | Plasma Ball | `mode_2DPlasmaball` | Open | — | 2D topology and renderer state |
| 179 | Flow Stripe | `mode_FlowStripe` | Open | — | Palette and effect-specific sliders |
| 180 | Hiphotic | `mode_2DHiphotic` | Open | — | 2D topology and renderer state |
| 181 | Sindots | `mode_2DSindots` | Open | — | 2D topology and renderer state |
| 182 | DNA Spiral | `mode_2DDNASpiral` | Open | — | 2D topology and renderer state |
| 183 | Black Hole | `mode_2DBlackHole` | Open | — | 2D topology and renderer state |
| 184 | Wavesins | `mode_wavesins` | Open | — | Palette and effect-specific sliders |
| 185 | Rocktaves | `mode_rocktaves` | Open | — | GEQ / volume / peak frames and per-node audio state |
| 186 | Akemi | `mode_2DAkemi` | Open | — | 2D topology and GEQ / volume / peak frames |
