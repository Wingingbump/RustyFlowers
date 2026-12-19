# Rusty Flowers 🌷

A procedural 3D flower bouquet generator. Every petal, stem, leaf, paper sheet and satin bow
is generated in **Rust**, compiled to **WebAssembly**, and rendered with **WebGL2**.

- Roses, peonies, ranunculus, carnations, lilies, hydrangeas, tulips, daisies and anemones, plus
  spray-rose buds, baby's breath, lavender, eucalyptus and layered greenery
- Carnations and peony centres are built from nested, accordion-pleated frill rings (pinked edges on
  carnations) that never cut through each other; tulips are egg-shaped cups whose petals are sized so
  neighbours never cross
- Flowers bloom open when a bouquet is grown, and sway gently in a breeze
- Tight, physical packing: the tie squeezes the heads together until they rest on each other,
  small heads nestle between big ones, and any remaining holes get a bud or a leaf cluster
- Collision-aware arranging: flowers are spaced by their real footprint, stems are routed inside
  the wrap to an evenly cut bundle, and leaves/fillers never pass through paper or petals
- Rendering: shadow-mapped sunlight, ambient occlusion baked in Rust, bump-mapped petal and leaf
  veins, petal translucency and sheen
- 6 palettes × 6 wrapping papers, 7–30 stems, and a seed for every bouquet (≈4 billion of them)
- Each bouquet gets a generated name; links are shareable (`#seed=…&stems=…&palette=…&wrap=…`)
- "Save PNG" downloads a postcard of the current view

## How it works

```
src/
  math.rs      vectors, bases, camera matrices
  rng.rs       deterministic SplitMix64 (same seed → same bouquet)
  mesh.rs      parametric surface → triangle mesh (grids, tubes, ellipsoids)
  flowers.rs   petal surface model + each flower type, leaves, fillers
  bouquet.rs   arrangement (squeezed sphere packing, gap filling), greenery, collision checks, naming
  wrap.rs      paper wrap, stem routing and ribbon (the wrap's shape is the collision boundary)
  ao.rs        voxel-based ambient occlusion bake
  lib.rs       C-ABI exports for the browser
web/
  index.html, style.css
  main.js      loads the .wasm, uploads its buffers to WebGL2, shading + UI
```

The wasm module has **no imports and no bindgen glue**: JavaScript calls `generate(...)`, then reads
the vertex/index buffers straight out of wasm memory. The bloom animation re-runs the Rust generator
every frame with a different `open` value. Topology and randomness don't change, only the petal angles.

## Build

Requires Rust (stable). Then:

```powershell
./build.ps1        # Windows
./build.sh         # macOS / Linux
```

This produces `web/rusty_flowers.wasm` (~100 KB).

## Run locally

The page uses ES modules and fetches the .wasm, so it must be served over http (not opened as a file):

```
python -m http.server 8000 --directory web
```

Then open http://localhost:8000.

## Put it on your website

Upload the four files in `web/` (`index.html`, `style.css`, `main.js`, `rusty_flowers.wasm`) to any
static host: GitHub Pages, Netlify, Cloudflare Pages, or a folder on your existing site. Nothing runs
server-side. If your host serves `.wasm` with the wrong MIME type, it still works (there's a fallback).

To embed it inside another page:

```html
<iframe src="/flowers/" style="width:100%;height:700px;border:0" title="Bouquet generator"></iframe>
```

URL options: `?still` turns off animation and auto-rotation (good for static embeds), and with it,
`&open=0.3` shows the flowers part-way open. `&yaw=`, `&pitch=` and `&zoom=` set the starting view
(e.g. `?still&pitch=1.0&zoom=0.6` looks down into the bouquet). `&focus=1` aims the camera at the
flowers instead of the whole bouquet (handy with a low `zoom`), and `&solo=N` makes every flower one
variety (0 rose, 1 peony, 2 tulip, 3 daisy, 4 anemone, 5 ranunculus, 6 carnation, 7 lily, 8 hydrangea).

## Test

```
cargo test --release
```
