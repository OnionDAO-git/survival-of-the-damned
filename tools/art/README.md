# Art bake pipeline

Run from the repository root:

```sh
npm ci --prefix tools/art
node tools/art/bake.mjs
```

`npm ci` is needed after a fresh checkout only. The bake is offline and deterministic for fixed inputs; generated GLBs are uncompressed so the wasm client has no Draco decoder dependency.

To refresh just the guide text and icons without touching models or the Rust roster:

```sh
node tools/art/bake.mjs --guide-only
```

To bake only the environment meshes (no survivors, guide, or roster) — useful when iterating on `design/assets/`:

```sh
node tools/art/bake.mjs --world-only
```

Portraits are generated separately. With `design/previews` served on loopback port 3600
(`python3 -m http.server 3600 --bind 127.0.0.1 --directory design/previews` if not already running),
run `node tools/e2e/portraits.mjs` from the repository root using the project's Playwright installation.
This renders the recolored preview models to `assets/portraits/<character-id>.webp`.

## Inputs and selection

- Survivor lore records: `design/previews/characters.js` (all 20, sorted by their preview `order`).
- Armory records: `design/previews/items.js` (all 40, sorted by `order`).
- Armory icons: `design/previews/item-icons.js` (`PREVIEW_ITEM_ICONS`). The bake matches `itemId` to each armory `id`, requires 40 unique, complete mappings, and copies each original SVG string unchanged to `item.iconSvg`. The guide renders these as rarity-colored CSS masks, not inline markup.
- Survivor model selection: `design/previews/character-assets.js`, which maps every survivor to one licensed Basic Character — Wardrobe GLB in `design/previews/assets/characters/` and records the rationale for the outfit/body-style compromise.
- Environment meshes: all 97 GLBs in `design/assets/` — the 35 existing assets plus 62 settlement assets (`city|west|east|north|south-*` prefixes): 27 decorated prebuild scenes across the five licensed packs (metropolis, nature, arctic-station, wasteland, desert-kingdom) plus 35 other assets (standalone structures, road/junction tiles, and props). Alongside the original existing set there are three groups of biome-themed aliases — `district-*` (Loop/forest: tower, hotel, oak — sourced from a birch, pine — sourced from a staked sapling, rock), `frontier-*` (snow/desert: palm, ice, lab, cargo, wall), and `salvage-*` (wasteland: rock, ruin, crate, sedan, truck) — whose sources are recorded in the provenance text files next to them in `design/assets/`. The settlement sources are stored Draco-compressed in the repository (see `tools/art/compress-settlements.mjs`, which quantizes positions/colors/normals and verifies the round-trip); the bake decodes them like any other input, so re-running the bake is required after any asset addition or recompression.

The preview data files are evaluated in a Node `vm` context; they are data inputs only, not browser runtime dependencies.

## Assumptions and transformations

- Source characters face +Z, are rigged with `mixamorig:` bones, contain one skin, and have material names used by the preview recolorer.
- Each survivor is recolored in linear color space using the exact preview palette mapping (`skin`, `hair`, clothing, leather, fur, shoes, trim, accent; cloth-like fallback to primary). The textured `face` material and unrelated metal/gold materials are preserved.
- Arms are relaxed downward and forward for a two-handed weapon stance rather than left in the source T-pose. The root is rotated 180° so characters face -Z, scaled uniformly so total height is 1.78 m, and the source feet remain at y=0.
- Skinning, textures, skeleton hierarchy, and the original material slots are preserved. No animations are added.
- World sources are one node/mesh/primitive with vertex colors. Node transforms are baked into vertex positions, then positions are normalized independently into x/z ∈ [-0.5, 0.5], y ∈ [0, 1]. This canonical unit footprint lets gameplay transforms supply exact full sizes. `COLOR_0` is preserved.
- Heavy world meshes are simplified with meshoptimizer using a permissive 0.1 normalized-radius error limit and component pruning: repeated trees/ruins and ordinary set dressing target about 1,500 triangles, the salvage cars and `frontier-wall` about 3,000, large non-temple structures (including `salvage-ruin` and `frontier-lab`) about 4,000, and `doric-temple` 20,000. Numbered settlement prefabs (`east-1` etc.) target 12,000, settlement road/junction tiles 1,400, and other settlement props 3,000. Small meshes are left unchanged. Flat road/junction tiles with zero Y extent are collapsed to y=0 rather than rejected as degenerate (their normalized validation expects a flat y range); zero extent in X or Z remains a hard failure. The flat-shaded sources duplicate vertices at most face boundaries, so identical positions are welded before simplification (averaging duplicate-position `COLOR_0` values) and smooth normals are reconstructed afterward; the vertex-color attribute itself is always retained.
- Every output is validated for finite vertex positions, absence of `KHR_draco_mesh_compression`, survivor skin/height/pose/recoloring, world single-primitive shape, vertex-data normalization, and `COLOR_0`.

## Outputs

- `assets/survivors/<character-id>.glb` — 20 game-ready survivors.
- `assets/world/<name>.glb` — 97 normalized environment meshes.
- `assets/guide.json` — `{ "characters": [...], "items": [...] }` containing the original preview records plus `iconSvg` on each item.
- `src/world_render/roster.rs` — deterministic survivor ID roster in preview order.
- `crates/shared/src/map/prefabs.rs` — generated `prefab(name)` lookup mapping every settlement alias to its natural (pre-normalization) XYZ size in metres at 5-decimal precision plus a 6×6 row-major cover height grid (row 0 at normalized z=-0.5, column 0 at x=-0.5). For numbered prefabs the grid is computed from the final normalized baked primitive: each cell is sampled at 3×3 evenly spaced subcell centers against the XZ-projected triangles (vertical projections skipped), and the maximum barycentric height is quantized to `round(clamp(y,0,1)*255)`. This is a per-part cover approximation — it follows the model's actual roofline rather than a solid box over the whole footprint. Roads, junctions, and props carry `&[0; 36]`.
- `design/systems/settlement-assets.js` — generated sorted `settlementAssets` array of the settlement aliases (no extensions) for the design preview.

Both settlement metadata files are regenerated by every world bake (`--world-only` or full); the bake hard-fails unless exactly 35 non-settlement and 62 settlement source GLBs are present.

## License and provenance

Character GLBs derive from the purchased threejsassets.com **Basic Character — Wardrobe** pack. The pack commercial license permits use and re-export in shipped end products for the licensee, but does not permit public resale, mirroring, or redistribution as a standalone asset library. Keep these derivatives inside the licensed private project/distribution context; see `design/previews/licenses/character-model-basic-wardrobe-LICENSE.txt`. Three.js itself is MIT-licensed (`design/previews/licenses/threejs-LICENSE`).

The SVG icons embedded in `guide.json` are the licensed threejsassets.com artwork used by the preview. Each entry in `design/previews/item-icons.js` records its `iconName`, `category`, and `sourceUrl`. The icons remain subject to their own asset licenses; do not redistribute them as a standalone collection.

The original environment GLBs are existing low-poly assets already present in `design/assets/`; this pipeline only decodes, normalizes, simplifies, and re-exports them for the game. The newer `district-*`, `frontier-*`, and `salvage-*` meshes derive from licensed threejsassets.com packs — each group ships with a provenance text file in `design/assets/` (`district.txt`, `frontier.txt`, `salvage.txt`) recording which pack and source file each alias came from; these files record sources, not license terms. The covering license is `design/previews/licenses/threejsassets-lifetime-license.txt`.
