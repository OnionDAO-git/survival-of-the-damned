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

Portraits are generated separately. With `design/previews` served on loopback port 3600
(`python3 -m http.server 3600 --bind 127.0.0.1 --directory design/previews` if not already running),
run `node tools/e2e/portraits.mjs` from the repository root using the project's Playwright installation.
This renders the recolored preview models to `assets/portraits/<character-id>.webp`.

## Inputs and selection

- Survivor lore records: `design/previews/characters.js` (all 20, sorted by their preview `order`).
- Armory records: `design/previews/items.js` (all 40, sorted by `order`).
- Armory icons: `design/previews/item-icons.js` (`PREVIEW_ITEM_ICONS`). The bake matches `itemId` to each armory `id`, requires 40 unique, complete mappings, and copies each original SVG string unchanged to `item.iconSvg`. The guide renders these as rarity-colored CSS masks, not inline markup.
- Survivor model selection: `design/previews/character-assets.js`, which maps every survivor to one licensed Basic Character — Wardrobe GLB in `design/previews/assets/characters/` and records the rationale for the outfit/body-style compromise.
- Environment meshes: all 20 GLBs in `design/assets/`.

The preview data files are evaluated in a Node `vm` context; they are data inputs only, not browser runtime dependencies.

## Assumptions and transformations

- Source characters face +Z, are rigged with `mixamorig:` bones, contain one skin, and have material names used by the preview recolorer.
- Each survivor is recolored in linear color space using the exact preview palette mapping (`skin`, `hair`, clothing, leather, fur, shoes, trim, accent; cloth-like fallback to primary). The textured `face` material and unrelated metal/gold materials are preserved.
- Arms are relaxed downward and forward for a two-handed weapon stance rather than left in the source T-pose. The root is rotated 180° so characters face -Z, scaled uniformly so total height is 1.78 m, and the source feet remain at y=0.
- Skinning, textures, skeleton hierarchy, and the original material slots are preserved. No animations are added.
- World sources are one node/mesh/primitive with vertex colors. Node transforms are baked into vertex positions, then positions are normalized independently into x/z ∈ [-0.5, 0.5], y ∈ [0, 1]. This canonical unit footprint lets gameplay transforms supply exact full sizes. `COLOR_0` is preserved.
- Heavy world meshes are simplified with meshoptimizer using a permissive 0.1 normalized-radius error limit and component pruning: repeated trees/ruins and ordinary set dressing target about 1,500 triangles, large non-temple structures about 4,000, and `doric-temple` 20,000. Small meshes are left unchanged. The flat-shaded sources duplicate vertices at most face boundaries, so identical positions are welded before simplification (averaging duplicate-position `COLOR_0` values) and smooth normals are reconstructed afterward; the vertex-color attribute itself is always retained.
- Every output is validated for finite vertex positions, absence of `KHR_draco_mesh_compression`, survivor skin/height/pose/recoloring, world single-primitive shape, vertex-data normalization, and `COLOR_0`.

## Outputs

- `assets/survivors/<character-id>.glb` — 20 game-ready survivors.
- `assets/world/<name>.glb` — 20 normalized environment meshes.
- `assets/guide.json` — `{ "characters": [...], "items": [...] }` containing the original preview records plus `iconSvg` on each item.
- `src/world_render/roster.rs` — deterministic survivor ID roster in preview order.

## License and provenance

Character GLBs derive from the purchased threejsassets.com **Basic Character — Wardrobe** pack. The pack commercial license permits use and re-export in shipped end products for the licensee, but does not permit public resale, mirroring, or redistribution as a standalone asset library. Keep these derivatives inside the licensed private project/distribution context; see `design/previews/licenses/character-model-basic-wardrobe-LICENSE.txt`. Three.js itself is MIT-licensed (`design/previews/licenses/threejs-LICENSE`).

The SVG icons embedded in `guide.json` are the licensed threejsassets.com artwork used by the preview. Each entry in `design/previews/item-icons.js` records its `iconName`, `category`, and `sourceUrl`. The icons remain subject to their own asset licenses; do not redistribute them as a standalone collection.

The environment GLBs are project-generated low-poly assets already present in `design/assets/`; this pipeline only decodes, normalizes, simplifies, and re-exports them for the game.
