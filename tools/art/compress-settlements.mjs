import assert from 'node:assert/strict';
import { readdir, rename, rm, stat } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { getBounds, NodeIO } from '@gltf-transform/core';
import { ALL_EXTENSIONS } from '@gltf-transform/extensions';
import { draco } from '@gltf-transform/functions';
import draco3d from 'draco3dgltf';

const dir = fileURLToPath(new URL('../../design/assets/', import.meta.url));
const io = new NodeIO().registerExtensions(ALL_EXTENSIONS).registerDependencies({
  'draco3d.encoder': await draco3d.createEncoderModule(),
  'draco3d.decoder': await draco3d.createDecoderModule(),
});

function inspect(doc) {
  const root = doc.getRoot();
  const primitives = root.listMeshes().flatMap(mesh => mesh.listPrimitives());
  assert.equal(primitives.length, 1, 'expected one primitive');
  const [prim] = primitives;
  assert.equal(prim.getMode(), 4, 'expected triangles');
  const position = prim.getAttribute('POSITION');
  assert.equal(position.getType(), 'VEC3');
  assert.equal(prim.getAttribute('NORMAL')?.getType(), 'VEC3');
  assert.match(prim.getAttribute('COLOR_0')?.getType(), /^VEC[34]$/);
  for (const attr of prim.listAttributes()) {
    assert.equal(attr.getCount(), position.getCount());
    assert(attr.getArray() instanceof Float32Array, 'bake requires float attributes');
    assert(attr.getArray().every(Number.isFinite), 'non-finite attribute');
  }
  const p = position.getArray();
  const indices = prim.getIndices().getArray();
  assert(indices.length && indices.length % 3 === 0);
  assert(indices.every(i => i < position.getCount()));
  // Draco reorders vertices and may omit zero-area faces.
  let degenerate = 0;
  for (let i = 0; i < indices.length; i += 3) {
    const a = indices[i] * 3, b = indices[i + 1] * 3, c = indices[i + 2] * 3;
    const x = p[b] - p[a], y = p[b + 1] - p[a + 1], z = p[b + 2] - p[a + 2];
    const u = p[c] - p[a], v = p[c + 1] - p[a + 1], w = p[c + 2] - p[a + 2];
    if (y * w === z * v && z * u === x * w && x * v === y * u) degenerate++;
  }
  const { min, max } = getBounds(root.getDefaultScene() ?? root.listScenes()[0]);
  const bounds = [...min, ...max];
  assert(bounds.every(Number.isFinite));
  return { bounds, triangles: indices.length / 3, degenerate,
    compressed: doc.hasExtension('KHR_draco_mesh_compression') };
}

async function compress(file) {
  const original = await stat(file);
  const doc = await io.read(file);
  const source = inspect(doc);
  if (source.compressed) return { saved: 0, status: 'already compressed' };

  const temp = path.join(dir, `.${path.basename(file)}.${process.pid}.tmp.glb`);
  try {
    await doc.transform(draco({ quantizePosition: 16, quantizeColor: 12, quantizeNormal: 10 }));
    await io.write(temp, doc);
    const result = inspect(await io.read(temp));
    assert(result.compressed, 'missing Draco extension');
    const drift = Math.max(...result.bounds.map((v, i) => Math.abs(v - source.bounds[i])));
    assert(drift <= 0.002, `bounds drift ${drift}`);
    const lost = source.triangles - result.triangles;
    assert(lost >= 0 && lost <= source.degenerate, `lost ${lost} faces, ${source.degenerate} degenerate`);
    const saved = original.size - (await stat(temp)).size;
    if (saved <= 0) return { saved: 0, status: 'not smaller' };
    const current = await stat(file);
    assert(current.ino === original.ino && current.mtimeMs === original.mtimeMs, 'source changed');
    await rename(temp, file);
    return { saved, drift, lost, status: 'compressed' };
  } finally {
    await rm(temp, { force: true });
  }
}

const files = (await readdir(dir)).filter(name => /^(city|east|north|south|west)-.+\.glb$/.test(name));
let saved = 0, after = 0, lost = 0, maxDrift = 0;
for (const name of files.sort()) {
  const file = path.join(dir, name);
  try {
    const result = await compress(file);
    console.log(name, result.status, result.saved);
    saved += result.saved;
    lost += result.lost ?? 0;
    maxDrift = Math.max(maxDrift, result.drift ?? 0);
  } catch (error) {
    console.error(name, error.message);
    process.exitCode = 1;
  }
  after += (await stat(file)).size;
}
console.log({ count: files.length, before: after + saved, after, saved, lost, maxDrift });
