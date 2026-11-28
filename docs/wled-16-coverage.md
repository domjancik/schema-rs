# Native coverage for WLED 16.0.1

This ledger uses the 216 registered IDs in the [official WLED 16.0.1 release](https://github.com/wled/WLED/releases/tag/v16.0.1), pinned to [29b389df1c1a](https://github.com/wled/WLED/tree/29b389df1c1aaec6ff53aea742d17063b985906c). The numeric IDs and names come from [FX.h](https://github.com/wled/WLED/blob/29b389df1c1aaec6ff53aea742d17063b985906c/wled00/FX.h) and [FX.cpp](https://github.com/wled/WLED/blob/29b389df1c1aaec6ff53aea742d17063b985906c/wled00/FX.cpp). IDs 142 and 169–171 have no registration. Geometry and input notes describe the release inventory.

Schéma implements behavior for 18 IDs and has 198 open. There are zero full firmware parity verifications against this release. The evidence column names the current mode's known checks. A Schéma output check establishes our own semantics. The Wipe comparison uses historical v0.15.1. Prior renderer-only results are in [the development reference](wled-renderer-integration.md). See [the native source guide](wled-effects.md) for authoring and known deviations.

| ID | Upstream effect | Upstream geometry | Native mode and behavior | Current evidence | Input or outstanding dependency |
| ---: | --- | --- | --- | --- | --- |
| 0 | Solid | Strip | `Solid`. Uniform RGB source | Schéma tests | — |
| 1 | Blink | Strip | `Blink`. Palette and background duty cycle | Schéma timing samples | — |
| 2 | Breathe | Strip | `Breath`. Sinusoidal brightness | No firmware samples | — |
| 3 | Wipe | Strip | `Wipe`. Alternating moving color front | Four v0.15.1 phase masks | — |
| 4 | Wipe Random | Strip | Open | — | Native algorithm |
| 5 | Random Colors | Strip | Open | — | Native algorithm |
| 6 | Sweep | Strip | Open | — | Native algorithm |
| 7 | Dynamic | Strip | Open | — | Native algorithm |
| 8 | Colorloop | Strip | `Colorloop`. Uniform hue cycle | Schéma selector and output | — |
| 9 | Rainbow | Strip | `Rainbow`. Moving hue gradient | Schéma color samples | — |
| 10 | Scan | Strip | `Scan`. Oscillating color band | No firmware samples | — |
| 11 | Scan Dual | Strip | Open | — | Native algorithm |
| 12 | Fade | Strip | `Fade`. Linear brightness triangle wave | No firmware samples | — |
| 13 | Theater | Strip | `Theater`. Moving equally spaced lamps | No firmware samples | — |
| 14 | Theater Rainbow | Strip | Open | — | Native algorithm |
| 15 | Running | Strip | `Running`. Traveling brightness wave | No firmware samples | — |
| 16 | Saw | Strip | Open | — | Native algorithm |
| 17 | Twinkle | Strip | `Twinkle`. Seeded staggered pulses | Schéma checkpoint replay | — |
| 18 | Dissolve | Strip | Open | — | Native algorithm |
| 19 | Dissolve Rnd | Strip | Open | — | Native algorithm |
| 20 | Sparkle | Strip | Open | — | Native algorithm |
| 21 | Sparkle Dark | Strip | Open | — | Native algorithm |
| 22 | Sparkle+ | Strip | Open | — | Native algorithm |
| 23 | Strobe | Strip | Open | — | Native algorithm |
| 24 | Strobe Rainbow | Strip | Open | — | Native algorithm |
| 25 | Strobe Mega | Strip | Open | — | Native algorithm |
| 26 | Blink Rainbow | Strip | Open | — | Native algorithm |
| 27 | Android | Strip | Open | — | Native algorithm |
| 28 | Chase | Strip | `Chase`. Moving palette band | Schéma selector, controls and output | — |
| 29 | Chase Random | Strip | Open | — | Native algorithm |
| 30 | Chase Rainbow | Strip | Open | — | Native algorithm |
| 31 | Chase Flash | Strip | Open | — | Native algorithm |
| 32 | Chase Flash Rnd | Strip | Open | — | Native algorithm |
| 33 | Rainbow Runner | Strip | Open | — | Native algorithm |
| 34 | Colorful | Strip | Open | — | Native algorithm |
| 35 | Traffic Light | Strip | Open | — | Native algorithm |
| 36 | Sweep Random | Strip | Open | — | Native algorithm |
| 37 | Chase 2 | Strip | Open | — | Native algorithm |
| 38 | Aurora | Strip | Open | — | Native algorithm |
| 39 | Stream | Strip | Open | — | Native algorithm |
| 40 | Scanner | Strip | Open | — | Native algorithm |
| 41 | Lighthouse | Strip | Open | — | Native algorithm |
| 42 | Fireworks | Strip + matrix | Open | — | Native algorithm, logical grid |
| 43 | Rain | Strip + matrix | Open | — | Native algorithm, logical grid |
| 44 | Tetrix | Strip | Open | — | Native algorithm |
| 45 | Fire Flicker | Strip | Open | — | Native algorithm |
| 46 | Gradient | Strip | Open | — | Native algorithm |
| 47 | Loading | Strip | Open | — | Native algorithm |
| 48 | Rolling Balls | Strip | Open | — | Native algorithm |
| 49 | Fairy | Strip | Open | — | Native algorithm |
| 50 | Two Dots | Strip | Open | — | Native algorithm |
| 51 | Fairytwinkle | Strip | Open | — | Native algorithm |
| 52 | Running Dual | Strip | Open | — | Native algorithm |
| 53 | Image | Strip + matrix | `Image`. GIF frame compositor with blur | Two-frame GIF, bundle and exact Schéma checkpoint replay | GIF resource |
| 54 | Chase 3 | Strip | Open | — | Native algorithm |
| 55 | Tri Wipe | Strip | Open | — | Native algorithm |
| 56 | Tri Fade | Strip | Open | — | Native algorithm |
| 57 | Lightning | Strip | Open | — | Native algorithm |
| 58 | ICU | Strip | Open | — | Native algorithm |
| 59 | Multi Comet | Strip | Open | — | Native algorithm |
| 60 | Scanner Dual | Strip | Open | — | Native algorithm |
| 61 | Stream 2 | Strip | Open | — | Native algorithm |
| 62 | Oscillate | Strip | Open | — | Native algorithm |
| 63 | Pride 2015 | Strip | Open | — | Native algorithm |
| 64 | Juggle | Strip | Open | — | Native algorithm |
| 65 | Palette | Strip + matrix | Open | — | Native algorithm, logical grid |
| 66 | Fire 2012 | Strip | `Fire`. Seeded heat diffusion | Schéma fixed-step and checkpoint replay | — |
| 67 | Colorwaves | Strip | Open | — | Native algorithm |
| 68 | Bpm | Strip | Open | — | Native algorithm |
| 69 | Fill Noise | Strip | Open | — | Native algorithm |
| 70 | Noise 1 | Strip | Open | — | Native algorithm |
| 71 | Noise 2 | Strip | Open | — | Native algorithm |
| 72 | Noise 3 | Strip | Open | — | Native algorithm |
| 73 | Noise 4 | Strip | Open | — | Native algorithm |
| 74 | Colortwinkles | Strip | Open | — | Native algorithm |
| 75 | Lake | Strip | Open | — | Native algorithm |
| 76 | Meteor | Strip | Open | — | Native algorithm |
| 77 | Copy Segment | Strip + matrix | `Copy Segment`. Copy child or prior fixture, transpose and color adjustment | Schéma source matrix transpose | Child color bank or fixture |
| 78 | Railway | Strip | Open | — | Native algorithm |
| 79 | Ripple | Strip + matrix | `Ripple`. Expanding ring on the strip | No firmware samples | — |
| 80 | Twinklefox | Strip | Open | — | Native algorithm |
| 81 | Twinklecat | Strip | Open | — | Native algorithm |
| 82 | Halloween Eyes | Strip + matrix | Open | — | Native algorithm, logical grid |
| 83 | Solid Pattern | Strip | Open | — | Native algorithm |
| 84 | Solid Pattern Tri | Strip | Open | — | Native algorithm |
| 85 | Spots | Strip | Open | — | Native algorithm |
| 86 | Spots Fade | Strip | Open | — | Native algorithm |
| 87 | Glitter | Strip | Open | — | Native algorithm |
| 88 | Candle | Strip | Open | — | Native algorithm |
| 89 | Fireworks Starburst | Strip | Open | — | Native algorithm |
| 90 | Fireworks 1D | Strip + matrix | Open | — | Native algorithm, logical grid |
| 91 | Bouncing Balls | Strip | Open | — | Native algorithm |
| 92 | Sinelon | Strip | Open | — | Native algorithm |
| 93 | Sinelon Dual | Strip | Open | — | Native algorithm |
| 94 | Sinelon Rainbow | Strip | Open | — | Native algorithm |
| 95 | Popcorn | Strip | Open | — | Native algorithm |
| 96 | Drip | Strip | Open | — | Native algorithm |
| 97 | Plasma | Strip | Open | — | Native algorithm |
| 98 | Percent | Strip | Open | — | Native algorithm |
| 99 | Ripple Rainbow | Strip + matrix | Open | — | Native algorithm, logical grid |
| 100 | Heartbeat | Strip | Open | — | Native algorithm |
| 101 | Pacifica | Strip | Open | — | Native algorithm |
| 102 | Candle Multi | Strip | Open | — | Native algorithm |
| 103 | Solid Glitter | Strip | Open | — | Native algorithm |
| 104 | Sunrise | Strip | Open | — | Native algorithm |
| 105 | Phased | Strip | Open | — | Native algorithm |
| 106 | Twinkleup | Strip | Open | — | Native algorithm |
| 107 | Noise Pal | Strip | Open | — | Native algorithm |
| 108 | Sine | Strip | Open | — | Native algorithm |
| 109 | Phased Noise | Strip | Open | — | Native algorithm |
| 110 | Flow | Strip | Open | — | Native algorithm |
| 111 | Chunchun | Strip | Open | — | Native algorithm |
| 112 | Dancing Shadows | Strip | Open | — | Native algorithm |
| 113 | Washing Machine | Strip | Open | — | Native algorithm |
| 114 | Rotozoomer | Matrix | `Plasma Rotozoom`. Rotating 2D plasma field | Schéma two-row color samples | — |
| 115 | Blends | Strip | Open | — | Native algorithm |
| 116 | TV Simulator | Strip | Open | — | Native algorithm |
| 117 | Dynamic Smooth | Strip | Open | — | Native algorithm |
| 118 | Spaceships | Matrix | Open | — | Native algorithm, logical grid |
| 119 | Crazy Bees | Matrix | Open | — | Native algorithm, logical grid |
| 120 | Ghost Rider | Matrix | Open | — | Native algorithm, logical grid |
| 121 | Blobs | Matrix | Open | — | Native algorithm, logical grid |
| 122 | Scrolling Text | Matrix | Open | — | Native algorithm, logical grid, text rasterization |
| 123 | Drift Rose | Matrix | Open | — | Native algorithm, logical grid |
| 124 | Distortion Waves | Matrix | Open | — | Native algorithm, logical grid |
| 125 | Soap | Matrix | Open | — | Native algorithm, logical grid |
| 126 | Octopus | Matrix | Open | — | Native algorithm, logical grid |
| 127 | Waving Cell | Matrix | Open | — | Native algorithm, logical grid |
| 128 | Pixels | Strip | Open | — | Native algorithm, analyzed audio frames |
| 129 | Pixelwave | Strip | Open | — | Native algorithm, analyzed audio frames |
| 130 | Juggles | Strip | Open | — | Native algorithm, analyzed audio frames |
| 131 | Matripix | Strip | Open | — | Native algorithm, analyzed audio frames |
| 132 | Gravimeter | Strip | `Gravimeter`. Level with falling peak | Schéma injected audio | Simulated audio or analyzed audio slot |
| 133 | Plasmoid | Strip | Open | — | Native algorithm, analyzed audio frames |
| 134 | Puddles | Strip | Open | — | Native algorithm, analyzed audio frames |
| 135 | Midnoise | Strip | Open | — | Native algorithm, analyzed audio frames |
| 136 | Noisemeter | Strip | Open | — | Native algorithm, analyzed audio frames |
| 137 | Freqwave | Strip | Open | — | Native algorithm, analyzed audio frames |
| 138 | Freqmatrix | Strip | Open | — | Native algorithm, analyzed audio frames |
| 139 | GEQ | Matrix | Open | — | Native algorithm, logical grid, analyzed audio frames |
| 140 | Waterfall | Strip | Open | — | Native algorithm, analyzed audio frames |
| 141 | Freqpixels | Strip | Open | — | Native algorithm, analyzed audio frames |
| 143 | Noisefire | Strip | Open | — | Native algorithm, analyzed audio frames |
| 144 | Puddlepeak | Strip | Open | — | Native algorithm, analyzed audio frames |
| 145 | Noisemove | Strip | Open | — | Native algorithm, analyzed audio frames |
| 146 | Noise2D | Matrix | Open | — | Native algorithm, logical grid |
| 147 | Perlin Move | Strip | Open | — | Native algorithm |
| 148 | Ripple Peak | Strip | Open | — | Native algorithm, analyzed audio frames |
| 149 | Firenoise | Matrix | Open | — | Native algorithm, logical grid |
| 150 | Squared Swirl | Matrix | Open | — | Native algorithm, logical grid |
| 151 | PacMan | Strip | Open | — | Native algorithm, sprite provenance and data |
| 152 | DNA | Matrix | Open | — | Native algorithm, logical grid |
| 153 | Matrix | Matrix | Open | — | Native algorithm, logical grid |
| 154 | Metaballs | Matrix | Open | — | Native algorithm, logical grid |
| 155 | Freqmap | Strip | Open | — | Native algorithm, analyzed audio frames |
| 156 | Gravcenter | Strip | Open | — | Native algorithm, analyzed audio frames |
| 157 | Gravcentric | Strip | Open | — | Native algorithm, analyzed audio frames |
| 158 | Gravfreq | Strip | Open | — | Native algorithm, analyzed audio frames |
| 159 | DJ Light | Strip | Open | — | Native algorithm, analyzed audio frames |
| 160 | Funky Plank | Matrix | Open | — | Native algorithm, logical grid, analyzed audio frames |
| 161 | Shimmer | Strip | Open | — | Native algorithm |
| 162 | Pulser | Matrix | Open | — | Native algorithm, logical grid |
| 163 | Blurz | Strip | Open | — | Native algorithm, analyzed audio frames |
| 164 | Drift | Matrix | Open | — | Native algorithm, logical grid |
| 165 | Waverly | Matrix | Open | — | Native algorithm, logical grid, analyzed audio frames |
| 166 | Sun Radiation | Matrix | Open | — | Native algorithm, logical grid |
| 167 | Colored Bursts | Matrix | Open | — | Native algorithm, logical grid |
| 168 | Julia | Matrix | Open | — | Native algorithm, logical grid |
| 172 | Game Of Life | Matrix | Open | — | Native algorithm, logical grid |
| 173 | Tartan | Matrix | Open | — | Native algorithm, logical grid |
| 174 | Polar Lights | Matrix | Open | — | Native algorithm, logical grid |
| 175 | Swirl | Matrix | Open | — | Native algorithm, logical grid, analyzed audio frames |
| 176 | Lissajous | Matrix | Open | — | Native algorithm, logical grid |
| 177 | Frizzles | Matrix | Open | — | Native algorithm, logical grid |
| 178 | Plasma Ball | Matrix | Open | — | Native algorithm, logical grid |
| 179 | Flow Stripe | Strip | Open | — | Native algorithm |
| 180 | Hiphotic | Matrix | Open | — | Native algorithm, logical grid |
| 181 | Sindots | Matrix | Open | — | Native algorithm, logical grid |
| 182 | DNA Spiral | Matrix | Open | — | Native algorithm, logical grid |
| 183 | Black Hole | Matrix | Open | — | Native algorithm, logical grid |
| 184 | Wavesins | Strip | Open | — | Native algorithm |
| 185 | Rocktaves | Strip | Open | — | Native algorithm, analyzed audio frames |
| 186 | Akemi | Matrix | Open | — | Native algorithm, logical grid, analyzed audio frames, sprite provenance and data |
| 187 | PS Volcano | Matrix | Open | — | Native algorithm, logical grid, particle simulation |
| 188 | PS Fire | Matrix | Open | — | Native algorithm, logical grid, particle simulation |
| 189 | PS Fireworks | Matrix | Open | — | Native algorithm, logical grid, particle simulation |
| 190 | PS Vortex | Matrix | Open | — | Native algorithm, logical grid, particle simulation |
| 191 | PS Fuzzy Noise | Matrix | Open | — | Native algorithm, logical grid, particle simulation |
| 192 | PS Ballpit | Matrix | Open | — | Native algorithm, logical grid, particle simulation |
| 193 | PS Box | Matrix | Open | — | Native algorithm, logical grid, particle simulation |
| 194 | PS Attractor | Matrix | Open | — | Native algorithm, logical grid, particle simulation |
| 195 | PS Impact | Matrix | Open | — | Native algorithm, logical grid, particle simulation |
| 196 | PS Waterfall | Matrix | Open | — | Native algorithm, logical grid, particle simulation |
| 197 | PS Spray | Matrix | Open | — | Native algorithm, logical grid, analyzed audio frames, particle simulation |
| 198 | PS GEQ 2D | Matrix | Open | — | Native algorithm, logical grid, analyzed audio frames, particle simulation |
| 199 | PS GEQ Nova | Matrix | Open | — | Native algorithm, logical grid, analyzed audio frames, particle simulation |
| 200 | PS Ghost Rider | Matrix | Open | — | Native algorithm, logical grid, particle simulation |
| 201 | PS Blobs | Matrix | Open | — | Native algorithm, logical grid, analyzed audio frames, particle simulation |
| 202 | PS DripDrop | Strip | Open | — | Native algorithm, particle simulation |
| 203 | PS Pinball | Strip | Open | — | Native algorithm, particle simulation |
| 204 | PS Dancing Shadows | Strip | Open | — | Native algorithm, particle simulation |
| 205 | PS Fireworks 1D | Strip | Open | — | Native algorithm, particle simulation |
| 206 | PS Sparkler | Strip | Open | — | Native algorithm, particle simulation |
| 207 | PS Hourglass | Strip | Open | — | Native algorithm, particle simulation |
| 208 | PS Spray 1D | Strip | Open | — | Native algorithm, particle simulation |
| 209 | PS 1D Balance | Strip | Open | — | Native algorithm, particle simulation |
| 210 | PS Chase | Strip | Open | — | Native algorithm, particle simulation |
| 211 | PS Starburst | Strip | Open | — | Native algorithm, particle simulation |
| 212 | PS GEQ 1D | Strip | Open | — | Native algorithm, analyzed audio frames, particle simulation |
| 213 | PS Fire 1D | Strip | Open | — | Native algorithm, particle simulation |
| 214 | PS Sonic Stream | Strip | Open | — | Native algorithm, analyzed audio frames, particle simulation |
| 215 | PS Sonic Boom | Strip | Open | — | Native algorithm, analyzed audio frames, particle simulation |
| 216 | PS Springy | Strip | Open | — | Native algorithm, analyzed audio frames, particle simulation |
| 217 | PS Galaxy | Matrix | Open | — | Native algorithm, logical grid, particle simulation |
| 218 | Color Clouds | Strip | Open | — | Native algorithm |
| 219 | Slow Transition | Strip | Open | — | Native algorithm |
