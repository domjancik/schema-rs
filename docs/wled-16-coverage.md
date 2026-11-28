# WLED 16.0.1 coverage

Stable IDs and names follow [WLED 16.0.1 at 29b389df1c1a](https://github.com/wled/WLED/tree/29b389df1c1aaec6ff53aea742d17063b985906c/wled00). Each ID below has a block in Schéma when the companion is installed. Geometry smoke covers three engine ticks on a 31-pixel strip or a 17×9 matrix per supported geometry. Firmware frame evidence is called out by effect. See [installation and fidelity limits](wled-renderer-integration.md).

| ID | Name | Geometry | Engine implementation | Verified behavior | Additional inputs |
| ---: | --- | --- | --- | --- | --- |
| 0 | Solid | Strip | Source-derived renderer | Geometry smoke, reference RGB | — |
| 1 | Blink | Strip | Source-derived renderer | Geometry smoke, four upstream phase samples | — |
| 2 | Breathe | Strip | Source-derived renderer | Geometry smoke | — |
| 3 | Wipe | Strip | Source-derived renderer | Geometry smoke | — |
| 4 | Wipe Random | Strip | Source-derived renderer | Geometry smoke | — |
| 5 | Random Colors | Strip | Source-derived renderer | Geometry smoke | — |
| 6 | Sweep | Strip | Source-derived renderer | Geometry smoke | — |
| 7 | Dynamic | Strip | Source-derived renderer | Geometry smoke | — |
| 8 | Colorloop | Strip | Source-derived renderer | Geometry smoke | — |
| 9 | Rainbow | Strip | Source-derived renderer | Geometry smoke | — |
| 10 | Scan | Strip | Source-derived renderer | Geometry smoke | — |
| 11 | Scan Dual | Strip | Source-derived renderer | Geometry smoke | — |
| 12 | Fade | Strip | Source-derived renderer | Geometry smoke | — |
| 13 | Theater | Strip | Source-derived renderer | Geometry smoke | — |
| 14 | Theater Rainbow | Strip | Source-derived renderer | Geometry smoke | — |
| 15 | Running | Strip | Source-derived renderer | Geometry smoke | — |
| 16 | Saw | Strip | Source-derived renderer | Geometry smoke | — |
| 17 | Twinkle | Strip | Source-derived renderer | Geometry smoke | — |
| 18 | Dissolve | Strip | Source-derived renderer | Geometry smoke | — |
| 19 | Dissolve Rnd | Strip | Source-derived renderer | Geometry smoke | — |
| 20 | Sparkle | Strip | Source-derived renderer | Geometry smoke | — |
| 21 | Sparkle Dark | Strip | Source-derived renderer | Geometry smoke | — |
| 22 | Sparkle+ | Strip | Source-derived renderer | Geometry smoke | — |
| 23 | Strobe | Strip | Source-derived renderer | Geometry smoke | — |
| 24 | Strobe Rainbow | Strip | Source-derived renderer | Geometry smoke | — |
| 25 | Strobe Mega | Strip | Source-derived renderer | Geometry smoke | — |
| 26 | Blink Rainbow | Strip | Source-derived renderer | Geometry smoke | — |
| 27 | Android | Strip | Source-derived renderer | Geometry smoke | — |
| 28 | Chase | Strip | Source-derived renderer | Geometry smoke | — |
| 29 | Chase Random | Strip | Source-derived renderer | Geometry smoke | — |
| 30 | Chase Rainbow | Strip | Source-derived renderer | Geometry smoke | — |
| 31 | Chase Flash | Strip | Source-derived renderer | Geometry smoke | — |
| 32 | Chase Flash Rnd | Strip | Source-derived renderer | Geometry smoke | — |
| 33 | Rainbow Runner | Strip | Source-derived renderer | Geometry smoke | — |
| 34 | Colorful | Strip | Source-derived renderer | Geometry smoke | — |
| 35 | Traffic Light | Strip | Source-derived renderer | Geometry smoke | — |
| 36 | Sweep Random | Strip | Source-derived renderer | Geometry smoke | — |
| 37 | Chase 2 | Strip | Source-derived renderer | Geometry smoke | — |
| 38 | Aurora | Strip | Source-derived renderer | Geometry smoke | — |
| 39 | Stream | Strip | Source-derived renderer | Geometry smoke | — |
| 40 | Scanner | Strip | Source-derived renderer | Geometry smoke | — |
| 41 | Lighthouse | Strip | Source-derived renderer | Geometry smoke | — |
| 42 | Fireworks | Strip + matrix | Source-derived renderer | Geometry smoke | — |
| 43 | Rain | Strip + matrix | Source-derived renderer | Geometry smoke | — |
| 44 | Tetrix | Strip | Source-derived renderer | Geometry smoke | — |
| 45 | Fire Flicker | Strip | Source-derived renderer | Geometry smoke | — |
| 46 | Gradient | Strip | Source-derived renderer | Geometry smoke | — |
| 47 | Loading | Strip | Source-derived renderer | Geometry smoke | — |
| 48 | Rolling Balls | Strip | Source-derived renderer | Geometry smoke | — |
| 49 | Fairy | Strip | Source-derived renderer | Geometry smoke | — |
| 50 | Two Dots | Strip | Source-derived renderer | Geometry smoke | — |
| 51 | Fairytwinkle | Strip | Source-derived renderer | Geometry smoke | — |
| 52 | Running Dual | Strip | Source-derived renderer | Geometry smoke | — |
| 53 | Image | Strip + matrix | Schéma GIF adapter | Two-frame GIF, bundle and session restore | GIF resource |
| 54 | Chase 3 | Strip | Source-derived renderer | Geometry smoke | — |
| 55 | Tri Wipe | Strip | Source-derived renderer | Geometry smoke | — |
| 56 | Tri Fade | Strip | Source-derived renderer | Geometry smoke | — |
| 57 | Lightning | Strip | Source-derived renderer | Geometry smoke | — |
| 58 | ICU | Strip | Source-derived renderer | Geometry smoke | — |
| 59 | Multi Comet | Strip | Source-derived renderer | Geometry smoke | — |
| 60 | Scanner Dual | Strip | Source-derived renderer | Geometry smoke | — |
| 61 | Stream 2 | Strip | Source-derived renderer | Geometry smoke | — |
| 62 | Oscillate | Strip | Source-derived renderer | Geometry smoke | — |
| 63 | Pride 2015 | Strip | Source-derived renderer | Geometry smoke | — |
| 64 | Juggle | Strip | Source-derived renderer | Geometry smoke | — |
| 65 | Palette | Strip + matrix | Source-derived renderer | Geometry smoke | — |
| 66 | Fire 2012 | Strip | Source-derived renderer | Geometry smoke, seeded replay and palette edit | — |
| 67 | Colorwaves | Strip | Source-derived renderer | Geometry smoke | — |
| 68 | Bpm | Strip | Source-derived renderer | Geometry smoke | — |
| 69 | Fill Noise | Strip | Source-derived renderer | Geometry smoke | — |
| 70 | Noise 1 | Strip | Source-derived renderer | Geometry smoke | — |
| 71 | Noise 2 | Strip | Source-derived renderer | Geometry smoke | — |
| 72 | Noise 3 | Strip | Source-derived renderer | Geometry smoke | — |
| 73 | Noise 4 | Strip | Source-derived renderer | Geometry smoke | — |
| 74 | Colortwinkles | Strip | Source-derived renderer | Geometry smoke | — |
| 75 | Lake | Strip | Source-derived renderer | Geometry smoke | — |
| 76 | Meteor | Strip | Source-derived renderer | Geometry smoke | — |
| 77 | Copy Segment | Strip + matrix | Schéma layer adapter, firmware color math | Matrix transpose and direct color input | Child color bank or fixture |
| 78 | Railway | Strip | Source-derived renderer | Geometry smoke | — |
| 79 | Ripple | Strip + matrix | Source-derived renderer | Geometry smoke | — |
| 80 | Twinklefox | Strip | Source-derived renderer | Geometry smoke | — |
| 81 | Twinklecat | Strip | Source-derived renderer | Geometry smoke | — |
| 82 | Halloween Eyes | Strip + matrix | Source-derived renderer | Geometry smoke | — |
| 83 | Solid Pattern | Strip | Source-derived renderer | Geometry smoke | — |
| 84 | Solid Pattern Tri | Strip | Source-derived renderer | Geometry smoke | — |
| 85 | Spots | Strip | Source-derived renderer | Geometry smoke | — |
| 86 | Spots Fade | Strip | Source-derived renderer | Geometry smoke | — |
| 87 | Glitter | Strip | Source-derived renderer | Geometry smoke | — |
| 88 | Candle | Strip | Source-derived renderer | Geometry smoke | — |
| 89 | Fireworks Starburst | Strip | Source-derived renderer | Geometry smoke | — |
| 90 | Fireworks 1D | Strip + matrix | Source-derived renderer | Geometry smoke | — |
| 91 | Bouncing Balls | Strip | Source-derived renderer | Geometry smoke | — |
| 92 | Sinelon | Strip | Source-derived renderer | Geometry smoke | — |
| 93 | Sinelon Dual | Strip | Source-derived renderer | Geometry smoke | — |
| 94 | Sinelon Rainbow | Strip | Source-derived renderer | Geometry smoke | — |
| 95 | Popcorn | Strip | Source-derived renderer | Geometry smoke | — |
| 96 | Drip | Strip | Source-derived renderer | Geometry smoke | — |
| 97 | Plasma | Strip | Source-derived renderer | Geometry smoke | — |
| 98 | Percent | Strip | Source-derived renderer | Geometry smoke | — |
| 99 | Ripple Rainbow | Strip + matrix | Source-derived renderer | Geometry smoke | — |
| 100 | Heartbeat | Strip | Source-derived renderer | Geometry smoke | — |
| 101 | Pacifica | Strip | Source-derived renderer | Geometry smoke | — |
| 102 | Candle Multi | Strip | Source-derived renderer | Geometry smoke | — |
| 103 | Solid Glitter | Strip | Source-derived renderer | Geometry smoke | — |
| 104 | Sunrise | Strip | Source-derived renderer | Geometry smoke | — |
| 105 | Phased | Strip | Source-derived renderer | Geometry smoke | — |
| 106 | Twinkleup | Strip | Source-derived renderer | Geometry smoke | — |
| 107 | Noise Pal | Strip | Source-derived renderer | Geometry smoke | — |
| 108 | Sine | Strip | Source-derived renderer | Geometry smoke | — |
| 109 | Phased Noise | Strip | Source-derived renderer | Geometry smoke | — |
| 110 | Flow | Strip | Source-derived renderer | Geometry smoke | — |
| 111 | Chunchun | Strip | Source-derived renderer | Geometry smoke | — |
| 112 | Dancing Shadows | Strip | Source-derived renderer | Geometry smoke | — |
| 113 | Washing Machine | Strip | Source-derived renderer | Geometry smoke | — |
| 114 | Rotozoomer | Matrix | Source-derived renderer | Geometry smoke | — |
| 115 | Blends | Strip | Source-derived renderer | Geometry smoke | — |
| 116 | TV Simulator | Strip | Source-derived renderer | Geometry smoke | — |
| 117 | Dynamic Smooth | Strip | Source-derived renderer | Geometry smoke | — |
| 118 | Spaceships | Matrix | Source-derived renderer | Geometry smoke | — |
| 119 | Crazy Bees | Matrix | Source-derived renderer | Geometry smoke | — |
| 120 | Ghost Rider | Matrix | Source-derived renderer | Geometry smoke | — |
| 121 | Blobs | Matrix | Source-derived renderer | Geometry smoke | — |
| 122 | Scrolling Text | Matrix | Source-derived renderer | Geometry smoke, scrolling text | Text |
| 123 | Drift Rose | Matrix | Source-derived renderer | Geometry smoke | — |
| 124 | Distortion Waves | Matrix | Source-derived renderer | Geometry smoke | — |
| 125 | Soap | Matrix | Source-derived renderer | Geometry smoke | — |
| 126 | Octopus | Matrix | Source-derived renderer | Geometry smoke | — |
| 127 | Waving Cell | Matrix | Source-derived renderer | Geometry smoke | — |
| 128 | Pixels | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 129 | Pixelwave | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 130 | Juggles | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 131 | Matripix | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 132 | Gravimeter | Strip | Source-derived renderer | Geometry smoke, injected audio | Simulated audio or analyzed audio slot |
| 133 | Plasmoid | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 134 | Puddles | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 135 | Midnoise | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 136 | Noisemeter | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 137 | Freqwave | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 138 | Freqmatrix | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 139 | GEQ | Matrix | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 140 | Waterfall | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 141 | Freqpixels | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 143 | Noisefire | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 144 | Puddlepeak | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 145 | Noisemove | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 146 | Noise2D | Matrix | Source-derived renderer | Geometry smoke | — |
| 147 | Perlin Move | Strip | Source-derived renderer | Geometry smoke | — |
| 148 | Ripple Peak | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 149 | Firenoise | Matrix | Source-derived renderer | Geometry smoke | — |
| 150 | Squared Swirl | Matrix | Source-derived renderer | Geometry smoke | — |
| 151 | PacMan | Strip | Source-derived renderer | Geometry smoke | — |
| 152 | DNA | Matrix | Source-derived renderer | Geometry smoke | — |
| 153 | Matrix | Matrix | Source-derived renderer | Geometry smoke | — |
| 154 | Metaballs | Matrix | Source-derived renderer | Geometry smoke | — |
| 155 | Freqmap | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 156 | Gravcenter | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 157 | Gravcentric | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 158 | Gravfreq | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 159 | DJ Light | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 160 | Funky Plank | Matrix | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 161 | Shimmer | Strip | Source-derived renderer | Geometry smoke | — |
| 162 | Pulser | Matrix | Source-derived renderer | Geometry smoke | — |
| 163 | Blurz | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 164 | Drift | Matrix | Source-derived renderer | Geometry smoke | — |
| 165 | Waverly | Matrix | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 166 | Sun Radiation | Matrix | Source-derived renderer | Geometry smoke | — |
| 167 | Colored Bursts | Matrix | Source-derived renderer | Geometry smoke | — |
| 168 | Julia | Matrix | Source-derived renderer | Geometry smoke | — |
| 172 | Game Of Life | Matrix | Source-derived renderer | Geometry smoke | — |
| 173 | Tartan | Matrix | Source-derived renderer | Geometry smoke | — |
| 174 | Polar Lights | Matrix | Source-derived renderer | Geometry smoke | — |
| 175 | Swirl | Matrix | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 176 | Lissajous | Matrix | Source-derived renderer | Geometry smoke | — |
| 177 | Frizzles | Matrix | Source-derived renderer | Geometry smoke | — |
| 178 | Plasma Ball | Matrix | Source-derived renderer | Geometry smoke | — |
| 179 | Flow Stripe | Strip | Source-derived renderer | Geometry smoke | — |
| 180 | Hiphotic | Matrix | Source-derived renderer | Geometry smoke | — |
| 181 | Sindots | Matrix | Source-derived renderer | Geometry smoke | — |
| 182 | DNA Spiral | Matrix | Source-derived renderer | Geometry smoke | — |
| 183 | Black Hole | Matrix | Source-derived renderer | Geometry smoke | — |
| 184 | Wavesins | Strip | Source-derived renderer | Geometry smoke | — |
| 185 | Rocktaves | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 186 | Akemi | Matrix | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 187 | PS Volcano | Matrix | Source-derived renderer | Geometry smoke | — |
| 188 | PS Fire | Matrix | Source-derived renderer | Geometry smoke | — |
| 189 | PS Fireworks | Matrix | Source-derived renderer | Geometry smoke | — |
| 190 | PS Vortex | Matrix | Source-derived renderer | Geometry smoke | — |
| 191 | PS Fuzzy Noise | Matrix | Source-derived renderer | Geometry smoke | — |
| 192 | PS Ballpit | Matrix | Source-derived renderer | Geometry smoke | — |
| 193 | PS Box | Matrix | Source-derived renderer | Geometry smoke | — |
| 194 | PS Attractor | Matrix | Source-derived renderer | Geometry smoke | — |
| 195 | PS Impact | Matrix | Source-derived renderer | Geometry smoke | — |
| 196 | PS Waterfall | Matrix | Source-derived renderer | Geometry smoke | — |
| 197 | PS Spray | Matrix | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 198 | PS GEQ 2D | Matrix | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 199 | PS GEQ Nova | Matrix | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 200 | PS Ghost Rider | Matrix | Source-derived renderer | Geometry smoke | — |
| 201 | PS Blobs | Matrix | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 202 | PS DripDrop | Strip | Source-derived renderer | Geometry smoke | — |
| 203 | PS Pinball | Strip | Source-derived renderer | Geometry smoke | — |
| 204 | PS Dancing Shadows | Strip | Source-derived renderer | Geometry smoke | — |
| 205 | PS Fireworks 1D | Strip | Source-derived renderer | Geometry smoke | — |
| 206 | PS Sparkler | Strip | Source-derived renderer | Geometry smoke | — |
| 207 | PS Hourglass | Strip | Source-derived renderer | Geometry smoke | — |
| 208 | PS Spray 1D | Strip | Source-derived renderer | Geometry smoke | — |
| 209 | PS 1D Balance | Strip | Source-derived renderer | Geometry smoke | — |
| 210 | PS Chase | Strip | Source-derived renderer | Geometry smoke | — |
| 211 | PS Starburst | Strip | Source-derived renderer | Geometry smoke | — |
| 212 | PS GEQ 1D | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 213 | PS Fire 1D | Strip | Source-derived renderer | Geometry smoke | — |
| 214 | PS Sonic Stream | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 215 | PS Sonic Boom | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 216 | PS Springy | Strip | Source-derived renderer | Geometry smoke | Simulated audio or analyzed audio slot |
| 217 | PS Galaxy | Matrix | Source-derived renderer | Geometry smoke | — |
| 218 | Color Clouds | Strip | Source-derived renderer | Geometry smoke | — |
| 219 | Slow Transition | Strip | Source-derived renderer | Geometry smoke | — |
