# Separate Rust WLED plugin distribution

The project owner chose a separately licensed plugin and asked for a reproducible native Rust porting method. This documents the proposed package and the current prototype. Schéma core retains its MIT terms. Public distribution and Vercel deployment are pending completion of the effect catalog and release review.

## Exact starting point and contents

WLED is pinned to [v16.0.1, 29b389df1c1aaec6ff53aea742d17063b985906c](https://github.com/wled/WLED/tree/29b389df1c1aaec6ff53aea742d17063b985906c). The [216-ID ledger](wled-16-coverage.md) distinguishes native behavior from upstream verification. Current Schéma is MIT, including the manifests for the engine and browser binding. The mainline increment at [3a7abcec30f2](https://github.com/domjancik/schema-rs/commit/3a7abcec30f2e03bdf1943651384087b082deab8) contains independently authored effects and GIF decoding against the Rust `gif` dependency, and no compiled WLED firmware or compatibility module.

| Input under consideration | Verified provenance at the pin | Proposed treatment |
| --- | --- | --- |
| Effect algorithms and IDs | [FX.cpp](https://github.com/wled/WLED/blob/29b389df1c1aaec6ff53aea742d17063b985906c/wled00/FX.cpp) and [FX.h](https://github.com/wled/WLED/blob/29b389df1c1aaec6ff53aea742d17063b985906c/wled00/FX.h) carry EUPL 1.2-or-later notices from Harm Aldick. FX.h also credits Blaz Kristan for Segment. FX.cpp has per-effect antecedents and contributor credits. | Port individual families to Rust. Record source path, revision, function, date and change summary against each port. Preserve function-specific attribution. Review the terms where upstream cites another project, including Adafruit's TV simulator and earlier FastLED effect authors. |
| Frame and segment helpers | [FX_fcn.cpp](https://github.com/wled/WLED/blob/29b389df1c1aaec6ff53aea742d17063b985906c/wled00/FX_fcn.cpp) credits Harm Aldick and [FX_2Dfcn.cpp](https://github.com/wled/WLED/blob/29b389df1c1aaec6ff53aea742d17063b985906c/wled00/FX_2Dfcn.cpp) credits Blaz Kristan, both under EUPL 1.2-or-later. | Keep engine ownership and the Schéma color-bank interface. Translate specific helpers needed for output and preserve their notices. Define clock, pixel limits, matrix mapping, seed and checkpoint differences explicitly. |
| Particle systems | [FXparticleSystem.cpp](https://github.com/wled/WLED/blob/29b389df1c1aaec6ff53aea742d17063b985906c/wled00/FXparticleSystem.cpp) and [FXparticleSystem.h](https://github.com/wled/WLED/blob/29b389df1c1aaec6ff53aea742d17063b985906c/wled00/FXparticleSystem.h) credit Damian Schneider under EUPL 1.2-or-later. | Native one- and two-dimensional storage, bounded initialization and integration, deterministic fixture-local random state. Keep particle code in the licensed effect module. |
| Palette and DSP primitives | WLED [palettes.cpp](https://github.com/wled/WLED/blob/29b389df1c1aaec6ff53aea742d17063b985906c/wled00/palettes.cpp) identifies the MIT FastLED 3.6.0 subset and separately credits gradient sources from cpt-city. Its [FastLED Slim notice](https://github.com/wled/WLED/blob/29b389df1c1aaec6ff53aea742d17063b985906c/wled00/src/dependencies/fastled_slim/LICENSE.txt) covers the adapted library. [FastLED 3.6.0 source](https://github.com/FastLED/FastLED/tree/23c67b720d09dc386799f310739bcae93163e646). | Preserve MIT notices for exact imported FastLED data or code. Audit the original creator/terms for each cpt-city gradient before importing it. Retain Schéma child stops as an ordinary input. Draw any WLED-specific normalization or interpolation copied from the pinned firmware into the EUPL module. |
| Audio and GIF input | The usermod [audio_reactive.cpp](https://github.com/wled/WLED/blob/29b389df1c1aaec6ff53aea742d17063b985906c/usermods/audioreactive/audio_reactive.cpp) exposes FFT bands, peak and dominant-frequency measurements. [image_loader.cpp](https://github.com/wled/WLED/blob/29b389df1c1aaec6ff53aea742d17063b985906c/wled00/image_loader.cpp) handles the firmware GIF path. | Keep hardware acquisition, firmware DSP and firmware GIF libraries out of the first combined release. Feed deterministic, versioned analysis frames into Rust effect code using Schéma input slots. Use the existing Rust GIF decoder and bundle resources. Any later reuse of usermod code receives a separate dependency audit. |
| Text and graphical assets | [fontmanager.cpp](https://github.com/wled/WLED/blob/29b389df1c1aaec6ff53aea742d17063b985906c/wled00/fontmanager.cpp) uses five headers under `wled00/src/font/`. The headers claim public-domain sources for Tom Thumb, TinyUnicode, 6×13 and c64esque and mention edits to some glyphs. The console font header needs its origin confirmed. Akemi's pixel data is embedded in FX.cpp. PacMan is a strip animation with distinct character references and procedural dots. | Confirm the underlying font and glyph terms or ship an authored font with documented metrics. Confirm rights for the built-in Akemi art and the use of named game references before distributing matching artwork or branding. Preserve resource-driven authoring even if a supplied default asset requires separate approval. |

## Plugin and host boundary

Build the WLED-derived Rust source in its own workspace with the EUPL-1.2-or-later notices. On Windows, macOS and Linux, ship an independently installed native runner with a versioned local standard-input/output protocol. For the browser, build the same Rust source as a standalone WASM module with its own linear memory. The Schéma engine Worker loads it independently and bridges whole color banks synchronously inside the Worker. The plugin has no network, file or hardware APIs in the browser contract. The native runner's OS permissions and installation trust need separate review. Core never installs executable bytes found in a project or transferred bundle.

An installed plugin supplies one selectable WLED source, a versioned effect/control schema and ordinary color banks with Schéma's composition behavior. The core owns revisions, active properties, driver ranges and scene/session persistence. The guest receives a bounded frame request and the prior validated per-node state. Returning state to the host keeps fixture/layer/driver identities isolated and makes checkpoint restore independent of process lifetime. A missing plugin must be explicit and preserve the authored settings. Native calls use complete frames with a deadline and a bounded pipe reader. Prototype measurements use a pipelined runner. Engine ordering and any available batching still need measurement in the integrated host.

The release keeps separate binaries, source distributions and license notices. The split describes how code is compiled, launched and distributed. The legal treatment of publishing the host and plugin together needs confirmation before a public combined experience is released. The pinned EUPL text in Articles 3 and 5 requires retained notices, prominent dated modification notices, and freely available machine-readable source. Article 11 addresses public electronic distribution information. MIT is absent from its Article 5 compatibility list. [Pinned WLED license](https://github.com/wled/WLED/blob/29b389df1c1aaec6ff53aea742d17063b985906c/LICENSE) · [European Commission EUPL 1.2 text](https://interoperable-europe.ec.europa.eu/collection/eupl/eupl-text-eupl-12)

The Schéma browser release already includes Three.js under MIT and jsQR under Apache-2.0 alongside qrcode-generator under MIT. License and notices for these and Cargo's actual resolved dependencies remain part of Schéma releases. Audit the plugin's separate resolved dependency set for each target. Sparkle and optional FTDI D2XX still have separate vendor terms in the native host releases. Existing user assets keep their own terms. The Carpushit provenance declares private/local use. The public browser/source package needs to exclude the scoped scene payload, use an authorized demo and verify its file manifest. [Current packaging paths](publishing.md) · [macOS options](macos.md)

## Corresponding source and notices

Publish versioned plugin releases with native artifacts, browser WASM, all required notices, a manifest with source commit and hashes, and a matching source archive. Source includes the generated and handwritten Rust, control inventory, generation tools, explicit normalization rules, build scripts, lockfiles and toolchain versions. Provide the source acquisition information or dependency sources needed to rebuild, including the exact upstream WLED revision. When Vercel distributes the optional plugin module, link its terms, notices and source from the app and verify the public responses anonymously. Preserve the host and plugin artifact identities independently.

## Port generator prototype

The generator uses pinned Clang 21.1.4 and an explicit C++ primitive interface. It extracts named effect bodies, preprocesses macros through Clang, and emits Rust from its typed AST. The inventory records all 216 official registrations and their controls. C-only transpilers do not handle the upstream C++ classes, references, templates and member calls directly. The prototype replaces device context with checked host shims and rejects unmatched AST constructs with source locations.

The separate local preview at 88cbf0971436 has 146 native Rust modes
out of the 216 official registrations. Windows native, Linux native and a
Chrome Worker matched 6,912 sampled frames against the development reference.
Another 5,760 cross-runtime frames exercise boundary combinations. The preview
package contains a separate browser WASM module and Windows x64, Linux x64 and
Linux ARM64 runners, with the corresponding plugin source and notices. Its
44 packaged file hashes were checked. ARM64 was cross-built. Testing did not
include physical fixtures.

The sampled matrix and audio modes exercise persistent trails, blur, shifts,
spectrum and pitch. A seeded reference build aligns narrow-range random draws
with the pinned firmware's arithmetic. Its Rain matrix divisor was restored
to the one in WLED 16.0.1. The samples leave wider settings and physical
hardware behavior unverified.

Image and Copy Segment have separate Schéma input tests. Image reads a
bundle GIF through the bounded host decoder and the engine's saved clock.
Copy Segment reads an ordered child bank or the previous published layer
or composite, and applies its WLED controls to the copied RGB pixels.
Both keep transparency, compose as normal Schéma banks, and ran inside
the Chrome engine Worker. No shared segment resource is required.

PS Spray 1D is the first mode to use the source-derived Rust particle pool.
The preview checks 48 source-reference frames. At 512 LEDs, a 65-frame
checkpoint was 7,217 JSON bytes. The browser Studio test also selects the
particle mode, composes a 63-pixel bank under Dim with an Intensity driver,
and replays the next frame after restoring the engine checkpoint.

The palette inventory accounts for all 59 upstream gradients. The [cpt-city
archive's distribution terms](https://phillips.shef.ac.uk/pub/cpt-city/notes/copyright)
require author-by-author review. For example, its [C3G package](https://phillips.shef.ac.uk/pub/cpt-city/pkg)
credits David Gowers for the default Fire gradient. The author record grants
free use. An additional distribution grant would be needed to ship it under
the archive's stated terms. Fire 2012 uses FastLED Lava by default. Its sampled strip trace matched
when both renderers used the same explicitly supplied palette.

The generated manifest provides one effect component with typed
controls. An actual Chrome Studio test switched between Solid and
Noise 1 and checked the dynamic controls. Blink was evaluated with an
Intensity driver, Dim composition, checkpoint replay and transparent
output with a diagnostic when the runtime was absent. Native loading
and removal also passed through the hosted Components endpoints on
loopback. Fire 2012 also passed through the Chrome engine Worker with a
72-pixel matrix, Dim composition and checkpoint replay. The GEQ mode received
16 analyzer bands through the engine audio input slot and rendered the matrix
without a runtime diagnostic. The Studio inspector
now exposes the effect labels for editable and drivable controls. The runner
was cross-compiled for Linux ARM64. Device execution is still unverified.

The optimized native Windows engine rendered 24 strips of 96 pixels
for 80 frames with p50 1.99 ms, p95 2.59 ms and zero drop diagnostics
in that run. The host and runner consumed approximately 141 ms and
16 ms of CPU respectively. Debug builds under concurrent compilation
dropped frames against the bounded deadline. These measurements cover
a light effect with one call per bank. Particle workloads and slower
target hardware still need measurement. A retest with the 75-mode preview build ran
the same fixture count at p95 3.02–3.16 ms per scene frame across two runs.
The packaged 100-mode build measured p95 2.78 ms under the same test.
All three runs had zero drop diagnostics.

The remaining 103 registered effects stay open. An automated lowering
probe records unsupported dependencies per ID. Typical uncovered constructs
include pointer scratch, analyzed audio, typed 1D/2D particles and
shared firmware color primitives. Clock-driven effects receive explicit engine time and elapsed-step input. Progressive variants need an accumulated phase or simulation state per node. The current output mask composes outside the plugin. New internal per-pixel field behavior is reserved for the separate simulation review.
