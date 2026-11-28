# Standalone WLED reference renderer

The app runs [native WLED modes](wled-effects.md). This separate development tool is useful for rendering source-derived comparison frames for [official WLED 16.0.1](https://github.com/wled/WLED/tree/29b389df1c1aaec6ff53aea742d17063b985906c). The renderer exposes 214 of the 216 official IDs and nine additional effects. Its missing official IDs are Image (53) and Copy Segment (77). This is reference coverage only.

The [pinned C++ renderer](https://github.com/bharvey88/esphome-wled-fx/tree/78361b97664e5a308eb3278fd8296f83f4fe30be) derives from WLED under the EUPL and distributes its port under GPLv3. The standalone adapter is GPLv3 and the builder writes the license with its output. Retain the pinned renderer sources, adapter and build instructions with any distribution of the companion and review applicable asset terms. [Renderer license](https://github.com/bharvey88/esphome-wled-fx/blob/78361b97664e5a308eb3278fd8296f83f4fe30be/LICENSE) · [Official EUPL text](https://eur-lex.europa.eu/eli/dec_impl/2017/863/oj/eng)

Build using WASI SDK 29's clang++ and the pinned renderer checkout. The reference smoke test exercises palettes, seeded checkpoint replay, matrix text and supplied audio in Node and Chrome.

```sh
python scripts/wled-renderer/build.py --source /path/to/esphome-wled-fx \
  --clang /path/to/wasi-sdk/bin/clang++ --output /scratch/wled-renderer.wasm
PLAYWRIGHT_MODULE=/path/to/playwright \
  node scripts/wled-renderer/verify.cjs /scratch/wled-renderer.wasm
```
