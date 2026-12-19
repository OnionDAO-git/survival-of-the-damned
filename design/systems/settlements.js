// Ease the terrain into broad building terraces; keep the dunes, ridges,
// blast depression and ocean falloff outside the street-front lots.
export function settlementGrade(x, z, height) {
  const across = Math.min(Math.abs(x), Math.abs(z));
  const along = Math.max(Math.abs(x), Math.abs(z));
  if (along < 22 || along > 57 || across > 32) return height;
  const east = x === along;
  const north = -z === along;
  const south = z === along;
  const width = south ? 29 : 21;
  const end = east ? 36 : north ? 42 : 51;
  const depth = east ? end + 14 * Math.min(1, Math.max(0, z / 6)) : end;
  const fade = Math.min(1, along - 22, (depth + 6 - along) / 6,
    (width + 3 - across) / 3, (along - across) / 3);
  if (fade <= 0) return height;
  const grade = 1.32 + (along - 23.4) * (north ? 0.085 : south ? 0.025 : 0.012);
  return height + (grade - height) * fade * fade * (3 - 2 * fade);
}

const turn = Math.PI / 2;

// Rows are [alias suffix, X, Z, longest footprint edge, yaw]. Scale the whole
// authored block uniformly, including its own paths, porches and accessories.
const lots = {
  city: [
    [1, -4.4, 10.6, 3.9, Math.PI], [2, 4.4, 10.6, 4],
    [3, -10.3, -4.2, 3.7, turn], [4, 10.3, -4.2, 3.7, -turn],
    [5, -10.6, 4.4, 4, turn], [6, 10.6, 4.4, 4, -turn],
    ['vehicle', 4.6, 1.65, 1.4, turn], ['vehicle', -1.65, -11, 1.3],
    ['vehicle', -11, -1.7, 1.4, -turn],
  ],
  west: [
    [1, -52.8, 5.3, 7.2, Math.PI], [2, -40.8, -6.7, 7.1],
    [3, -30.6, 5, 3, -turn], [4, -39, 14.3, 2.8, turn],
    [5, -30.5, 9, 1.7, -turn], [6, -34.6, -20.7, 5.8],
    [7, -50.5, -9.8, 8.4, 0.35], [8, -43.7, 17, 6.5],
    ['tent', -30.1, 14.6, 3.1, -turn], ['tent', -26, 12.4, 2.8, -1],
    ['utility', -31.5, 12.1, 1.4, -turn], ['barrier', -40.6, -2.3, 3.3],
    ['barrier', -37, 6, 3.4, turn],
  ],
  east: [
    [1, 25.7, 11.4, 5.9, turn], [2, 41.7, 10.2, 7.3, Math.PI],
    [3, 26.8, -8.6, 5.3, turn], [4, 25.8, -15.2, 5.7, turn],
    [5, 36.9, 21, 6.2, Math.PI], [6, 36.9, -15.6, 7, -turn],
    ['tower', 47.2, 20.3, 3.6, Math.PI], ['utility', 28.5, 8, 1.3, turn],
    ['barrier', 28.4, -2.4, 2], ['barrier', 34.2, 3.4, 2, turn],
    ['fence', 22.6, 10, 3.3, turn], ['fence', 22.6, 13.4, 3.3, turn],
    ['fence', 43.4, 19, 3.4],
  ],
  south: [
    [1, 14.7, 33, 4.6, turn], [2, 15, 38, 3.5, turn],
    [3, 25.2, 39.4, 7.7, -turn], [4, 5, 24.4, 4],
    [5, 11.8, 23.8, 7.4], [6, 24.8, 32.1, 7.5, -turn],
    [7, 14, 47, 9.4, Math.PI], [8, 24.7, 48, 6.6, -turn],
    ['stall', 5, 31.9, 3, Math.PI], ['stall', 8.6, 31.9, 3, Math.PI],
    ['utility', 15, 41.5, 2.2], ['barrier', -2.6, 24.5, 1.45],
    ['barrier', 2.6, 24.5, 1.45], ['barrier', 21.9, 34.1, 1.5, -turn],
  ],
  north: [
    [1, 9.5, -40, 8.2, turn], [2, -17.3, -33.8, 6.8],
    [3, 10.7, -23.8, 6, Math.PI], [4, 20.5, -39.4, 4, -turn],
    [5, 11.8, -32.6, 3.3], [6, -15.2, -24.4, 3.1, Math.PI],
    [7, -6.9, -24.1, 4.6, Math.PI],
    ['utility', -6.6, -32.9, 1.8], ['barrier', -3, -32, 3.1, turn],
    ['barrier', 3, -32, 3.1, turn], ['vehicle', 4.5, -24.5, 2.6],
    ['vehicle', 19.7, -31.7, 3, Math.PI],
  ],
};

export function buildSettlements(THREE, scene, cache, terrainHeight, placeModel) {
  for (const [district, parcels] of Object.entries(lots)) {
    for (const [id, x, z, span, yaw = 0] of parcels) {
      placeModel(`${district}-${id}.glb`, x, z, Infinity, yaw, -0.055, span);
    }
  }
  for (const side of [-1, 1]) {
    for (const d of [-12.8, -8.6, 8.6, 12.8]) {
      placeModel('city-lamp.glb', side * 1.7, d, 1.65, side > 0 ? Math.PI : 0);
      placeModel('city-lamp.glb', d, side * 1.7, 1.65, side * turn);
    }
    placeModel('city-barrier.glb', 0, side * 2.35, 0.55);
    placeModel('city-barrier.glb', side * 2.35, 0, 0.55, turn);
  }
  // Set the piers at sea level, not up on the sloping coastal terrain.
  for (const [name, x, z, span, yaw] of [
    ['north-8', 0, -66, 10, turn], ['south-9', 0, 63, 8, -turn],
  ]) {
    placeModel(`${name}.glb`, x, z, Infinity, yaw, -0.16 - terrainHeight(x, z), span);
  }

  // Grid origins are the bridge mouths. Intersections are a single tile,
  // never overlapping strips.
  function streetGrid(district, size, originX, originZ, routes) {
    const cells = new Map();
    for (const [i, j, di, dj, count] of routes) {
      for (let k = 0; k < count; k++) {
        const x = originX + size * (i + k * di);
        const z = originZ + size * (j + k * dj);
        const key = `${x},${z}`;
        const junction = cells.has(key) && district !== 'west';
        cells.set(key, { x, z, junction, horizontal: di !== 0 });
      }
    }
    for (const { x, z, junction, horizontal } of cells.values()) {
      const name = `${district}-${junction ? 'junction' : 'road'}`;
      const source = cache.get(`${name}.glb`);
      if (!source) continue;
      const bounds = new THREE.Box3().setFromObject(source);
      const extent = bounds.getSize(new THREE.Vector3());
      const center = bounds.getCenter(new THREE.Vector3());
      source.traverse(mesh => {
        if (!mesh.isMesh) return;
        // Bake local node transforms into a private copy before reshaping.
        const geometry = mesh.geometry.clone().applyMatrix4(mesh.matrixWorld);
        const pos = geometry.attributes.position;
        for (let n = 0; n < pos.count; n++) {
          const u = size * (pos.getX(n) - center.x) / extent.x;
          const v = size * (pos.getZ(n) - center.z) / extent.z;
          const dx = horizontal ? v : u;
          const dz = horizontal ? -u : v;
          const wx = x + dx, wz = z + dz;
          const relief = (pos.getY(n) - bounds.min.y) / extent.y;
          const ramp = district === 'city' ? Math.max(0, Math.max(Math.abs(wx), Math.abs(wz)) - 12.5) * 0.17 : 0;
          pos.setXYZ(n, dx, terrainHeight(wx, wz) + ramp + 0.085 + relief * 0.09, dz);
        }
        geometry.computeVertexNormals();
        geometry.computeBoundingBox();
        geometry.computeBoundingSphere();
        const tile = new THREE.Mesh(geometry, mesh.material);
        tile.name = name;
        tile.position.set(x, 0, z);
        tile.receiveShadow = true;
        scene.add(tile);
      });
    }
  }

  // [start X, start Z, step X, step Z, tile count]
  const avenues = [];
  for (const sign of [-1, 1]) {
    avenues.push([2 * sign, 0, sign, 0, 5], [0, 2 * sign, 0, sign, 5],
      [3 * sign, -3, 0, 1, 7], [-3, 3 * sign, 1, 0, 7]);
  }
  streetGrid('city', 2.3, 0, 0, avenues);
  streetGrid('west', 3.2, -25, 0, [[0, 0, -1, 0, 10], [-3, -5, 0, 1, 11]]);
  streetGrid('east', 3.2, 25, 0, [[0, 0, 1, 0, 4], [2, -5, 0, 1, 11], [2, 5, 1, 0, 6]]);
  streetGrid('north', 3.2, 0, -25, [[0, 0, 0, -1, 5], [-5, -1, 1, 0, 11], [5, -1, 0, -1, 5]]);
  streetGrid('south', 3.2, 0, 25, [[0, 0, 0, 1, 3], [-2, 1, 1, 0, 9], [6, 1, 0, 1, 7]]);
}
