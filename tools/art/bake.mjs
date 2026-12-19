import fs from 'node:fs';
import path from 'node:path';
import vm from 'node:vm';
import { fileURLToPath } from 'node:url';
import { NodeIO, getBounds } from '@gltf-transform/core';
import { ALL_EXTENSIONS } from '@gltf-transform/extensions';
import {
  clearNodeParent,
  clearNodeTransform,
  compactPrimitive,
  transformMesh,
} from '@gltf-transform/functions';
import draco3d from 'draco3dgltf';
import { MeshoptSimplifier } from 'meshoptimizer';
import {
  heightGridFromPrimitive,
  isNumberedPrefab,
  isRoadOrJunction,
  isSettlementAsset,
  writePrefabs,
} from './settlements.mjs';

const ART_DIR = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(ART_DIR, '../..');
const DESIGN = path.join(ROOT, 'design');
const CHARACTER_DIR = path.join(DESIGN, 'previews/assets/characters');
const WORLD_DIR = path.join(DESIGN, 'assets');
const OUT_SURVIVORS = path.join(ROOT, 'assets/survivors');
const OUT_WORLD = path.join(ROOT, 'assets/world');
const OUT_ROSTER = path.join(ROOT, 'src/world_render/roster.rs');
const OUT_GUIDE = path.join(ROOT, 'assets/guide.json');

const guideOnly = process.argv.includes('--guide-only');
const io = guideOnly ? null : new NodeIO()
  .registerExtensions(ALL_EXTENSIONS)
  .registerDependencies({ 'draco3d.decoder': await draco3d.createDecoderModule() });

function readPreviewData(file, key) {
  const filename = path.join(DESIGN, 'previews', file);
  const context = { window: {} };
  vm.createContext(context);
  vm.runInContext(fs.readFileSync(filename, 'utf8'), context, { filename });
  if (!Array.isArray(context.window[key])) throw new Error(`${file}: missing window.${key}`);
  return context.window[key];
}

function disposeDraco(doc) {
  doc
    .getRoot()
    .listExtensionsUsed()
    .find((e) => e.extensionName === 'KHR_draco_mesh_compression')
    ?.dispose();
}

function srgbChannelToLinear(value) {
  return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
}

function linearColor(value, fallback) {
  const input = value || fallback;
  const hex = input.startsWith('#') ? input.slice(1) : input;
  const n = Number.parseInt(hex.length === 3 ? hex.split('').map((c) => c + c).join('') : hex, 16);
  if (!Number.isFinite(n) || hex.length === 0) return linearColor(fallback, '#000000');
  return [
    srgbChannelToLinear(((n >> 16) & 255) / 255),
    srgbChannelToLinear(((n >> 8) & 255) / 255),
    srgbChannelToLinear((n & 255) / 255),
  ];
}

function mixColor(base, target, amount) {
  const t = linearColor(target, '#000000');
  const a = Math.max(0, Math.min(1, amount));
  return base.map((v, i) => v + (t[i] - v) * a);
}

function paletteFor(visual) {
  const skin = linearColor(visual.skin, '#b98762');
  const hair = linearColor(visual.hair, '#1f2937');
  const primary = linearColor(visual.primary, '#334155');
  const secondary = linearColor(visual.secondary, '#1e293b');
  const accent = linearColor(visual.accent, '#38bdf8');
  return {
    skin,
    hair,
    brow: hair,
    shirt: primary,
    pants: secondary,
    cloth: primary,
    clothAlt: secondary,
    clothTrim: accent,
    accent,
    fur: mixColor(secondary, '#ffffff', 0.34),
    leather: mixColor(secondary, '#000000', 0.12),
    leatherDark: mixColor(secondary, '#000000', 0.34),
    shoe: mixColor(secondary, '#000000', 0.42),
    shoeTrim: accent,
    shoeSole: mixColor(secondary, '#000000', 0.55),
    dark: mixColor(secondary, '#000000', 0.5),
  };
}

function applyPalette(doc, visual) {
  const palette = paletteFor(visual || {});
  let changed = 0;
  for (const material of doc.getRoot().listMaterials()) {
    const name = material.getName();
    let color = palette[name];
    if (!color && /cloth|fabric|robe|coat|jacket/i.test(name)) color = palette.shirt;
    if (!color) continue;
    const alpha = material.getBaseColorFactor()[3];
    material.setBaseColorFactor([...color, alpha]);
    changed += 1;
  }
  return changed;
}

function quatFromEulerXYZ(x, y, z) {
  const sx = Math.sin(x / 2);
  const cx = Math.cos(x / 2);
  const sy = Math.sin(y / 2);
  const cy = Math.cos(y / 2);
  const sz = Math.sin(z / 2);
  const cz = Math.cos(z / 2);
  return [
    sx * cy * cz + cx * sy * sz,
    cx * sy * cz - sx * cy * sz,
    cx * cy * sz + sx * sy * cz,
    cx * cy * cz - sx * sy * sz,
  ];
}

function rotateBone(doc, name, x, y, z) {
  const node = doc.getRoot().listNodes().find((n) => n.getName() === name);
  if (!node) return false;
  node.setRotation(quatFromEulerXYZ(x, y, z));
  return true;
}

function applyWeaponPose(doc) {
  let moved = 0;
  const rotate = (name, x, y, z) => {
    if (rotateBone(doc, name, x, y, z)) moved += 1;
  };
  rotate('mixamorig:LeftArm', 0, -2.03, -0.48);
  rotate('mixamorig:RightArm', 0, 1.68, 0.48);
  rotate('mixamorig:LeftForeArm', 0, -0.28, 0.66);
  rotate('mixamorig:RightForeArm', 0, 0.35, -0.66);
  rotate('mixamorig:LeftHand', 0, 0, 0);
  rotate('mixamorig:RightHand', 0, 0, 0);
  rotate('mixamorig:LeftUpLeg', 0, 0, 0.035);
  rotate('mixamorig:RightUpLeg', 0, 0, -0.035);
  rotate('mixamorig:Head', 0.025, -0.045, 0);
  return moved;
}

function scanDocument(doc) {
  const scan = {
    min: [Infinity, Infinity, Infinity],
    max: [-Infinity, -Infinity, -Infinity],
    vertices: 0,
    triangles: 0,
    finite: true,
    primitives: 0,
    hasColor: true,
  };
  for (const mesh of doc.getRoot().listMeshes()) {
    for (const prim of mesh.listPrimitives()) {
      scan.primitives += 1;
      const position = prim.getAttribute('POSITION');
      if (!position) throw new Error('primitive without POSITION');
      const array = position.getArray();
      scan.vertices += position.getCount();
      scan.triangles += Math.floor((prim.getIndices()?.getCount() ?? position.getCount()) / 3);
      scan.hasColor &&= Boolean(prim.getAttribute('COLOR_0'));
      for (let i = 0; i < array.length; i += 3) {
        for (let axis = 0; axis < 3; axis += 1) {
          const v = array[i + axis];
          if (!Number.isFinite(v)) scan.finite = false;
          scan.min[axis] = Math.min(scan.min[axis], v);
          scan.max[axis] = Math.max(scan.max[axis], v);
        }
      }
    }
  }
  return scan;
}

function validateCommon(doc, file) {
  const scan = scanDocument(doc);
  if (!scan.finite) throw new Error(`${file}: non-finite vertex bounds`);
  if (doc.getRoot().listExtensionsUsed().some((e) => e.extensionName === 'KHR_draco_mesh_compression')) {
    throw new Error(`${file}: draco extension remains after bake`);
  }
  return scan;
}

async function bakeSurvivor(character, asset) {
  const source = path.join(CHARACTER_DIR, asset.file);
  const doc = await io.read(source);
  disposeDraco(doc);

  const root = doc.getRoot();
  const scene = root.getDefaultScene() || root.listScenes()[0];
  const characterNode = root.listNodes().find((n) => n.getName() === 'Character');
  if (!characterNode) throw new Error(`${asset.file}: missing Character root`);
  if (root.listSkins().length !== 1) throw new Error(`${asset.file}: expected one skin`);

  const restBounds = getBounds(scene);
  const height = restBounds.max[1] - restBounds.min[1];
  if (!Number.isFinite(height) || height <= 0) throw new Error(`${asset.file}: invalid source height`);
  const scale = 1.78 / height;
  characterNode.setScale([scale, scale, scale]);
  characterNode.setRotation([0, 1, 0, 0]);

  const posed = applyWeaponPose(doc);
  const recolored = applyPalette(doc, character.visual);

  const out = path.join(OUT_SURVIVORS, `${character.id}.glb`);
  await io.write(out, doc);
  const written = await io.read(out);
  const scan = validateCommon(written, out);
  const bounds = getBounds(written.getRoot().getDefaultScene() || written.getRoot().listScenes()[0]);
  const bakedHeight = bounds.max[1] - bounds.min[1];
  if (Math.abs(bakedHeight - 1.78) > 0.002 || Math.abs(bounds.min[1]) > 0.002) {
    throw new Error(`${out}: expected feet at y=0 and height 1.78, got ${bounds.min[1]}..${bounds.max[1]}`);
  }
  if (written.getRoot().listSkins().length !== 1) throw new Error(`${out}: skin was not preserved`);
  if (posed < 8 || recolored < 4) throw new Error(`${out}: pose/recolor incomplete (${posed}/${recolored})`);
  return { id: character.id, file: asset.file, posed, recolored, scan };
}

function normalizationMatrix(bounds, { flatY = false, label = 'world mesh' } = {}) {
  const size = bounds.max.map((v, i) => v - bounds.min[i]);
  const bad = size
    .map((v, axis) => ({ v, axis }))
    .filter(({ v, axis }) => (!Number.isFinite(v) || v <= 1e-8) && !(flatY && axis === 1 && Number.isFinite(v) && v >= 0));
  if (bad.length) {
    const axes = bad.map(({ axis, v }) => `${'xyz'[axis]}(size ${v})`).join(', ');
    throw new Error(`degenerate world mesh bounds for ${label}: zero-size axes ${axes} in ${bounds.min}..${bounds.max}`);
  }
  const sx = 1 / size[0];
  // Flat roads/junctions have zero extent in Y: collapse rather than erase them.
  const sy = size[1] <= 1e-8 ? 0 : 1 / size[1];
  const sz = 1 / size[2];
  const cx = (bounds.min[0] + bounds.max[0]) / 2;
  const cz = (bounds.min[2] + bounds.max[2]) / 2;
  return [
    sx, 0, 0, 0,
    0, sy, 0, 0,
    0, 0, sz, 0,
    -cx * sx, -bounds.min[1] * sy, -cz * sz, 1,
  ];
}


function weldPositions(prim) {
  const position = prim.getAttribute('POSITION');
  const positions = position.getArray();
  if (!(positions instanceof Float32Array)) throw new Error('world POSITION must be float');
  const count = position.getCount();
  const remap = new Uint32Array(count);
  const keys = new Map();
  let weldedCount = 0;
  const keyFor = (vertex) => {
    const o = vertex * 3;
    const bits = new Uint32Array(new Float32Array(positions.slice(o, o + 3)).buffer);
    return `${bits[0]}:${bits[1]}:${bits[2]}`;
  };
  for (let vertex = 0; vertex < count; vertex += 1) {
    const key = keyFor(vertex);
    let next = keys.get(key);
    if (next === undefined) {
      next = weldedCount;
      weldedCount += 1;
      keys.set(key, next);
    }
    remap[vertex] = next;
  }
  if (weldedCount === count) return false;

  const attributes = prim.listSemantics().map((semantic) => prim.getAttribute(semantic));
  const occurrences = new Float32Array(weldedCount);
  for (let vertex = 0; vertex < count; vertex += 1) occurrences[remap[vertex]] += 1;
  for (const attribute of attributes) {
    const oldArray = attribute.getArray();
    if (!(oldArray instanceof Float32Array)) throw new Error('world vertex attributes must be float');
    const elements = attribute.getElementSize();
    const nextArray = new Float32Array(weldedCount * elements);
    for (let vertex = 0; vertex < count; vertex += 1) {
      const dst = remap[vertex] * elements;
      const src = vertex * elements;
      for (let element = 0; element < elements; element += 1) nextArray[dst + element] += oldArray[src + element];
    }
    for (let vertex = 0; vertex < weldedCount; vertex += 1) {
      const scale = 1 / occurrences[vertex];
      for (let element = 0; element < elements; element += 1) nextArray[vertex * elements + element] *= scale;
    }
    attribute.setArray(nextArray);
  }

  const indices = prim.getIndices();
  const oldIndices = indices.getArray();
  const IndexArray = weldedCount <= 65534 ? Uint16Array : Uint32Array;
  const nextIndices = new IndexArray(oldIndices.length);
  for (let i = 0; i < oldIndices.length; i += 1) nextIndices[i] = remap[oldIndices[i]];
  indices.setArray(nextIndices);
  return true;
}

function recomputeSmoothNormals(prim) {
  const positions = prim.getAttribute('POSITION').getArray();
  const indices = prim.getIndices().getArray();
  const normals = new Float32Array(positions.length);
  for (let i = 0; i < indices.length; i += 3) {
    const a = indices[i] * 3;
    const b = indices[i + 1] * 3;
    const c = indices[i + 2] * 3;
    const abx = positions[b] - positions[a];
    const aby = positions[b + 1] - positions[a + 1];
    const abz = positions[b + 2] - positions[a + 2];
    const acx = positions[c] - positions[a];
    const acy = positions[c + 1] - positions[a + 1];
    const acz = positions[c + 2] - positions[a + 2];
    const nx = aby * acz - abz * acy;
    const ny = abz * acx - abx * acz;
    const nz = abx * acy - aby * acx;
    for (const index of [a, b, c]) {
      normals[index] += nx;
      normals[index + 1] += ny;
      normals[index + 2] += nz;
    }
  }
  for (let i = 0; i < normals.length; i += 3) {
    const length = Math.hypot(normals[i], normals[i + 1], normals[i + 2]) || 1;
    normals[i] /= length;
    normals[i + 1] /= length;
    normals[i + 2] /= length;
  }
  prim.getAttribute('NORMAL').setArray(normals);
}


async function simplifyPrimitivePositions(prim, ratio) {
  await MeshoptSimplifier.ready;
  const position = prim.getAttribute('POSITION');
  const indices = prim.getIndices();
  const positions = position.getArray();
  const colors = prim.getAttribute('COLOR_0')?.getArray();
  const sourceIndices = indices.getArray();
  const targetCount = Math.floor((ratio * sourceIndices.length) / 3) * 3;
  const indexInput = sourceIndices instanceof Uint32Array ? sourceIndices : new Uint32Array(sourceIndices);
  const [nextIndices] = colors instanceof Float32Array
    ? MeshoptSimplifier.simplifyWithAttributes(
        indexInput,
        positions,
        3,
        colors,
        3,
        [0.5, 0.5, 0.5],
        null,
        targetCount,
        0.1,
        ['Prune'],
      )
    : MeshoptSimplifier.simplify(indexInput, positions, 3, targetCount, 0.1, ['Prune']);
  indices.setArray(position.getCount() <= 65534 ? new Uint16Array(nextIndices) : nextIndices);
  compactPrimitive(prim);
}

function targetTriangles(name, current) {
  if (name === 'doric-temple') return Math.min(current, 20_000);
  if (isNumberedPrefab(name)) return Math.min(current, 12_000);
  if (isRoadOrJunction(name)) return Math.min(current, 1_400);
  if (isSettlementAsset(name)) return Math.min(current, 3_000);
  if (['bunker', 'habitat-module', 'lookout-tower', 'salvage-ruin', 'frontier-lab'].includes(name)) return Math.min(current, 4_000);
  if (['salvage-sedan', 'salvage-truck', 'frontier-wall'].includes(name)) return Math.min(current, 3_000);
  return current > 1_800 ? 1_500 : current;
}

async function bakeWorld(file) {
  const name = path.basename(file, '.glb');
  const source = path.join(WORLD_DIR, file);
  const doc = await io.read(source);
  disposeDraco(doc);

  const root = doc.getRoot();
  const meshNodes = root.listNodes().filter((n) => n.getMesh());
  const mesh = root.listMeshes()[0];
  if (meshNodes.length !== 1 || root.listMeshes().length !== 1 || mesh.listPrimitives().length !== 1) {
    throw new Error(`${file}: expected one node, mesh, and primitive`);
  }

  clearNodeParent(meshNodes[0]);
  clearNodeTransform(meshNodes[0]);

  const scene = root.getDefaultScene() || root.listScenes()[0];
  const road = isRoadOrJunction(name);
  const naturalBounds = getBounds(scene);
  const naturalSize = naturalBounds.max.map((v, i) => v - naturalBounds.min[i]);
  transformMesh(mesh, normalizationMatrix(naturalBounds, { flatY: road, label: file }));

  const before = scanDocument(doc).triangles;
  const target = targetTriangles(name, before);
  const prim = mesh.listPrimitives()[0];
  if (target < before) {
    weldPositions(prim);
    await simplifyPrimitivePositions(prim, target / before);
    transformMesh(mesh, normalizationMatrix(getBounds(scene), { flatY: road, label: file }));
  }
  recomputeSmoothNormals(prim);

  for (const material of root.listMaterials()) {
    material.setBaseColorFactor([1, 1, 1, material.getBaseColorFactor()[3]]);
    material.setMetallicFactor(0);
    material.setRoughnessFactor(1);
  }

  const out = path.join(OUT_WORLD, file);
  await io.write(out, doc);
  const written = await io.read(out);
  const scan = validateCommon(written, out);
  if (scan.primitives !== 1) throw new Error(`${out}: expected a single primitive`);
  if (!scan.hasColor) throw new Error(`${out}: COLOR_0 was not preserved`);
  const tolerance = 0.002;
  const flat = road && naturalSize[1] <= 1e-8;
  const expected = [-0.5, 0, -0.5, 0.5, flat ? 0 : 1, 0.5];
  const actual = [...scan.min, ...scan.max];
  if (actual.some((v, i) => Math.abs(v - expected[i]) > tolerance)) {
    throw new Error(`${out}: invalid normalized bounds ${scan.min}..${scan.max}`);
  }
  const outNode = written.getRoot().listNodes().find((n) => n.getMesh());
  const identity = [0, 0, 0];
  if (!outNode || outNode.getTranslation().some((v, i) => Math.abs(v - identity[i]) > 1e-6) || outNode.getScale().some((v) => Math.abs(v - 1) > 1e-6)) {
    throw new Error(`${out}: normalization is not baked into vertex data`);
  }
  const report = { id: name, before, after: scan.triangles, vertices: scan.vertices };
  if (isSettlementAsset(name)) {
    report.size = naturalSize;
    report.heights = isNumberedPrefab(name) ? heightGridFromPrimitive(prim) : new Array(36).fill(0);
  }
  return report;
}

function writeRoster(characters) {
  const ids = characters.map((c) => c.id);
  const body = `// Generated by tools/art/bake.mjs; do not edit by hand.\npub const IDS: [&str; 20] = [\n${ids.map((id) => `    "${id}",`).join('\n')}\n];\n`;
  fs.writeFileSync(OUT_ROSTER, body);
}

async function bakeWorldModels() {
  const files = fs.readdirSync(WORLD_DIR).filter((f) => f.endsWith('.glb')).sort();
  const originalCount = files.filter((f) => !isSettlementAsset(path.basename(f, '.glb'))).length;
  if (originalCount !== 35) throw new Error(`expected 35 non-settlement world models, got ${originalCount}`);
  if (files.length - originalCount !== 62) throw new Error('expected 62 settlement assets');
  fs.mkdirSync(OUT_WORLD, { recursive: true });
  const worldReports = [];
  for (const file of files) {
    worldReports.push(await bakeWorld(file));
  }
  const settlementAliases = writePrefabs(worldReports);
  for (const report of worldReports) {
    console.log(`world ${report.id}: ${report.before} -> ${report.after} tris, ${report.vertices} vertices`);
  }
  console.log(`prefabs.rs + settlement-assets.js: ${settlementAliases.length} settlement assets`);
  return worldReports;
}

if (process.argv.includes('--world-only')) {
  await bakeWorldModels();
  process.exit(0);
}

const characters = readPreviewData('characters.js', 'PREVIEW_CHARACTERS').slice().sort((a, b) => a.order - b.order);
const items = readPreviewData('items.js', 'PREVIEW_ITEMS').slice().sort((a, b) => a.order - b.order);
const icons = readPreviewData('item-icons.js', 'PREVIEW_ITEM_ICONS');
const iconsById = new Map(icons.map(icon => [icon.itemId, icon]));
if (characters.length !== 20) throw new Error(`expected 20 characters, got ${characters.length}`);
if (items.length !== 40) throw new Error(`expected 40 armory records, got ${items.length}`);
if (icons.length !== 40 || iconsById.size !== 40 || new Set(items.map(item => item.id)).size !== 40) {
  throw new Error('expected 40 distinct item IDs and 40 distinct icon mappings');
}
for (const item of items) {
  const svg = iconsById.get(item.id)?.svg;
  if (typeof svg !== 'string' || !/^<svg\b[\s\S]*<\/svg>$/.test(svg.trim())) {
    throw new Error(`missing or invalid icon for ${item.id}`);
  }
  item.iconSvg = svg;
}
fs.mkdirSync(path.dirname(OUT_GUIDE), { recursive: true });
fs.writeFileSync(OUT_GUIDE, `${JSON.stringify({ characters, items }, null, 2)}\n`);
console.log(`guide.json: ${characters.length} characters, ${items.length} items, ${iconsById.size} icons`);
if (guideOnly) process.exit(0);

for (const dir of [OUT_SURVIVORS, OUT_WORLD, path.dirname(OUT_ROSTER)]) {
  fs.mkdirSync(dir, { recursive: true });
}
const characterAssets = readPreviewData('character-assets.js', 'PREVIEW_CHARACTER_ASSETS');
const assetsById = new Map(characterAssets.map((asset) => [asset.characterId, asset]));
for (const character of characters) {
  const asset = assetsById.get(character.id);
  if (!asset) throw new Error(`missing character asset mapping for ${character.id}`);
  if (!fs.existsSync(path.join(CHARACTER_DIR, asset.file))) throw new Error(`missing source ${asset.file}`);
}

writeRoster(characters);

const survivorReports = [];
for (const character of characters) {
  survivorReports.push(await bakeSurvivor(character, assetsById.get(character.id)));
}

await bakeWorldModels();

console.log(`roster.rs: ${characters.map((c) => c.id).join(', ')}`);
for (const report of survivorReports) {
  console.log(`survivor ${report.id}: ${report.scan.vertices} vertices, ${report.scan.triangles} tris, pose ${report.posed}, materials ${report.recolored}`);
}
console.log('bake complete');
