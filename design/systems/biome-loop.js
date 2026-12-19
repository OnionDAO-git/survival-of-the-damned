// Map Agent 3: Chicago Loop Downtown Polish
// Zero-import procedural Three.js module enhancing the central Chicago Loop (r < 16.5).
// Exports buildLoopPolish(THREE, scene, terrainHeight) -> { group, update(t) }.

// -----------------------------------------------------------------------------
// MODULE-LEVEL CONSTANTS & SHARED ASSET CACHE (Hoisted across calls per THREE)
// -----------------------------------------------------------------------------
const SHARED_ASSETS_BY_THREE = new WeakMap();

const PLAZA_RING_SPECS = Object.freeze([
  Object.freeze({ radius: 3.15, tube: 0.075, segs: 32, cyan: true, yOff: 0.18 }),
  Object.freeze({ radius: 6.4, tube: 0.06, segs: 48, cyan: false, yOff: 0.055 }),
  Object.freeze({ radius: 11.2, tube: 0.065, segs: 56, cyan: true, yOff: 0.055 }),
  Object.freeze({ radius: 15.85, tube: 0.09, segs: 64, cyan: true, yOff: 0.07 })
]);

const CARDINAL_ANGLES = Object.freeze([0, Math.PI / 2, Math.PI, -Math.PI / 2]);
const AVENUE_SIDE_OFFSETS = Object.freeze([-1.12, 1.12]);
const GRID_OFFSETS = Object.freeze([-11.4, -7.6, -3.8, 3.8, 7.6, 11.4]);

const GATE_DEFS = Object.freeze([
  Object.freeze({ name: 'EastGate', x: 16.2, z: 0, rotY: 0, accent: '#c084fc', phase: 0.0 }),
  Object.freeze({ name: 'NorthGate', x: 0, z: -16.2, rotY: Math.PI / 2, accent: '#93c5fd', phase: 1.55 }),
  Object.freeze({ name: 'WestGate', x: -16.2, z: 0, rotY: Math.PI, accent: '#4ade80', phase: 3.1 }),
  Object.freeze({ name: 'SouthGate', x: 0, z: 16.2, rotY: -Math.PI / 2, accent: '#f59e0b', phase: 4.65 })
]);

const GATE_PYLON_SIDES = Object.freeze([-2.25, 2.25]);

// Aligned with the downtown GLB placements in design/index.html
const TOWER_BEACONS = Object.freeze([
  Object.freeze({ x: 0, z: 0, height: 16.5, color: '#38bdf8', scale: 1.55, speed: 1.25, phase: 0.0, spire: true }),
  Object.freeze({ x: -4.5, z: -3.5, height: 13.5, color: '#38bdf8', scale: 1.05, speed: 1.4, phase: 0.85, spire: false }),
  Object.freeze({ x: 4.8, z: -2.5, height: 12.0, color: '#38bdf8', scale: 1.0, speed: 1.32, phase: 1.65, spire: false }),
  Object.freeze({ x: -5.2, z: 4.2, height: 9.2, color: '#fb7185', scale: 0.9, speed: 1.62, phase: 2.35, spire: false }),
  Object.freeze({ x: 5.2, z: 4.5, height: 8.8, color: '#fb7185', scale: 0.9, speed: 1.54, phase: 3.1, spire: false }),
  Object.freeze({ x: 0.4, z: 6.8, height: 7.6, color: '#f59e0b', scale: 0.85, speed: 1.72, phase: 3.85, spire: false }),
  Object.freeze({ x: -0.8, z: -7.2, height: 8.4, color: '#fb7185', scale: 0.88, speed: 1.48, phase: 4.55, spire: false }),
  Object.freeze({ x: 9.2, z: 1.5, height: 4.6, color: '#22d3ee', scale: 0.7, speed: 1.85, phase: 5.15, spire: false }),
  Object.freeze({ x: -9.0, z: -1.2, height: 4.6, color: '#22d3ee', scale: 0.7, speed: 1.78, phase: 5.8, spire: false })
]);

const BEACON_COLOR_GROUPS = Object.freeze([
  Object.freeze({ color: '#38bdf8', speed: 1.25, phase: 0.0 }),
  Object.freeze({ color: '#fb7185', speed: 1.55, phase: 2.35 }),
  Object.freeze({ color: '#f59e0b', speed: 1.72, phase: 3.85 }),
  Object.freeze({ color: '#22d3ee', speed: 1.82, phase: 5.15 })
]);

const INNER_LAMP_ANGLES = Object.freeze([
  0.42, 1.15,
  Math.PI * 0.5 + 0.42, Math.PI * 0.5 + 1.15,
  Math.PI + 0.42, Math.PI + 1.15,
  Math.PI * 1.5 + 0.42, Math.PI * 1.5 + 1.15
]);

function getSharedLoopAssets(THREE) {
  const canCache = (typeof THREE === 'object' && THREE !== null) || typeof THREE === 'function';
  if (canCache) {
    const cached = SHARED_ASSETS_BY_THREE.get(THREE);
    if (cached) return cached;
  }

  // Hoisted immutable shared geometries (unit box & octahedron eliminate 12 duplicate buffers)
  const unitBoxGeo = new THREE.BoxGeometry(1, 1, 1);
  const unitOctaGeo = new THREE.OctahedronGeometry(1, 0);

  const daisGeo = new THREE.CylinderGeometry(3.0, 3.35, 0.22, 8);
  const curbGeo = new THREE.RingGeometry(15.35, 16.3, 48);
  curbGeo.rotateX(-Math.PI / 2);

  const ringGeos = new Array(PLAZA_RING_SPECS.length);
  for (let i = 0; i < PLAZA_RING_SPECS.length; i++) {
    const spec = PLAZA_RING_SPECS[i];
    const rGeo = new THREE.TorusGeometry(spec.radius, spec.tube, 5, spec.segs);
    rGeo.rotateX(Math.PI / 2);
    ringGeos[i] = rGeo;
  }

  const turretBaseGeo = new THREE.CylinderGeometry(0.26, 0.32, 0.32, 6);
  const lensGeo = new THREE.CylinderGeometry(0.14, 0.14, 0.08, 6);
  lensGeo.rotateZ(Math.PI / 2);

  // Volumetric spotlight cone geometry: tip at origin, extending along +X outward over the moat
  const coneLength = 10.5;
  const spotConeOuterGeo = new THREE.ConeGeometry(2.35, coneLength, 10, 1, true);
  spotConeOuterGeo.translate(0, -coneLength * 0.5, 0);
  spotConeOuterGeo.rotateZ(Math.PI / 2);

  const spotConeInnerGeo = new THREE.ConeGeometry(1.05, coneLength * 0.85, 8, 1, true);
  spotConeInnerGeo.translate(0, -coneLength * 0.425, 0);
  spotConeInnerGeo.rotateZ(Math.PI / 2);

  const mastGeo = new THREE.CylinderGeometry(0.05, 0.1, 1.0, 5);
  const haloGeo = new THREE.SphereGeometry(0.55, 8, 6);
  const spireRingGeo = new THREE.TorusGeometry(0.85, 0.055, 5, 16);
  spireRingGeo.rotateX(Math.PI / 2);

  const plinthGeo = new THREE.CylinderGeometry(0.18, 0.24, 0.34, 6);
  const poleGeo = new THREE.CylinderGeometry(0.065, 0.1, 2.35, 6);
  const hoodGeo = new THREE.ConeGeometry(0.24, 0.16, 6);
  const poolGeo = new THREE.CircleGeometry(1.15, 10);
  poolGeo.rotateX(-Math.PI / 2);

  // Hoisted immutable static materials (Flat-shaded stylized low-poly palette)
  const matConcreteDark = new THREE.MeshStandardMaterial({
    color: '#293548',
    roughness: 0.85,
    metalness: 0.15,
    flatShading: true
  });

  const matArmorSlate = new THREE.MeshStandardMaterial({
    color: '#3f4f66',
    roughness: 0.62,
    metalness: 0.38,
    flatShading: true
  });

  const matSteelTrim = new THREE.MeshStandardMaterial({
    color: '#64748b',
    roughness: 0.45,
    metalness: 0.6,
    flatShading: true
  });

  const matNeonTeal = new THREE.MeshStandardMaterial({
    color: '#a5f3fc',
    emissive: '#22d3ee',
    emissiveIntensity: 1.4,
    roughness: 0.3,
    metalness: 0.1,
    flatShading: true
  });

  const matNeonAmber = new THREE.MeshStandardMaterial({
    color: '#fde68a',
    emissive: '#f59e0b',
    emissiveIntensity: 1.7,
    roughness: 0.3,
    metalness: 0.1,
    flatShading: true
  });

  const matRoadPad = new THREE.MeshStandardMaterial({
    color: '#1b2434',
    roughness: 0.92,
    metalness: 0.08,
    flatShading: true
  });

  const matLampBulb = new THREE.MeshStandardMaterial({
    color: '#e0f2fe',
    emissive: '#7dd3fc',
    emissiveIntensity: 2.1,
    roughness: 0.2,
    flatShading: true
  });

  const matLampPool = new THREE.MeshBasicMaterial({
    color: '#38bdf8',
    transparent: true,
    opacity: 0.16,
    blending: THREE.AdditiveBlending,
    depthWrite: false
  });

  const assets = {
    geometries: {
      unitBoxGeo,
      unitOctaGeo,
      daisGeo,
      curbGeo,
      ringGeos,
      turretBaseGeo,
      lensGeo,
      spotConeOuterGeo,
      spotConeInnerGeo,
      mastGeo,
      haloGeo,
      spireRingGeo,
      plinthGeo,
      poleGeo,
      hoodGeo,
      poolGeo
    },
    materials: {
      matConcreteDark,
      matArmorSlate,
      matSteelTrim,
      matNeonTeal,
      matNeonAmber,
      matRoadPad,
      matLampBulb,
      matLampPool
    }
  };

  if (canCache) {
    SHARED_ASSETS_BY_THREE.set(THREE, assets);
  }
  return assets;
}

function finalizeInstancedMesh(inst, computeBounds = true) {
  inst.instanceMatrix.needsUpdate = true;
  if (computeBounds && typeof inst.computeBoundingSphere === 'function') {
    inst.computeBoundingSphere();
  }
  return inst;
}

export function buildLoopPolish(THREE, scene, terrainHeight) {
  const group = new THREE.Group();
  group.name = 'ChicagoLoopPolish';

  const getY = typeof terrainHeight === 'function' ? terrainHeight : () => 0.9;

  // ---------------------------------------------------------------------------
  // HOISTED SHARED GEOMETRIES & MATERIALS
  // ---------------------------------------------------------------------------
  const { geometries, materials } = getSharedLoopAssets(THREE);
  const {
    unitBoxGeo,
    unitOctaGeo,
    daisGeo,
    curbGeo,
    ringGeos,
    turretBaseGeo,
    lensGeo,
    spotConeOuterGeo,
    spotConeInnerGeo,
    mastGeo,
    haloGeo,
    spireRingGeo,
    plinthGeo,
    poleGeo,
    hoodGeo,
    poolGeo
  } = geometries;

  const {
    matConcreteDark,
    matArmorSlate,
    matSteelTrim,
    matNeonTeal,
    matNeonAmber,
    matRoadPad,
    matLampBulb,
    matLampPool
  } = materials;

  // Hoisted animated materials (created once upfront, shared across all instances)
  const matNeonCyan = new THREE.MeshStandardMaterial({
    color: '#bae6fd',
    emissive: '#38bdf8',
    emissiveIntensity: 1.8,
    roughness: 0.25,
    metalness: 0.1,
    flatShading: true
  });

  const matSpotlightCone = new THREE.MeshBasicMaterial({
    color: '#7dd3fc',
    transparent: true,
    opacity: 0.13,
    blending: THREE.AdditiveBlending,
    side: THREE.DoubleSide,
    depthWrite: false
  });

  const matSpotlightCore = new THREE.MeshBasicMaterial({
    color: '#e0f2fe',
    transparent: true,
    opacity: 0.2,
    blending: THREE.AdditiveBlending,
    side: THREE.DoubleSide,
    depthWrite: false
  });

  const gateAccentMats = new Array(GATE_DEFS.length);
  for (let i = 0; i < GATE_DEFS.length; i++) {
    const def = GATE_DEFS[i];
    gateAccentMats[i] = {
      mat: new THREE.MeshStandardMaterial({
        color: '#ffffff',
        emissive: def.accent,
        emissiveIntensity: 1.8,
        roughness: 0.25,
        flatShading: true
      }),
      phase: def.phase
    };
  }

  // Hoisted rooftop beacon materials: 4 shared bulb materials (by color) + 1 shared additive halo material
  const beaconBulbMatByColor = Object.create(null);
  const beaconBulbMatGroups = new Array(BEACON_COLOR_GROUPS.length);
  for (let i = 0; i < BEACON_COLOR_GROUPS.length; i++) {
    const grp = BEACON_COLOR_GROUPS[i];
    const mat = new THREE.MeshStandardMaterial({
      color: '#ffffff',
      emissive: grp.color,
      emissiveIntensity: 2.0,
      roughness: 0.15,
      flatShading: true
    });
    beaconBulbMatByColor[grp.color] = mat;
    beaconBulbMatGroups[i] = {
      mat,
      speed: grp.speed,
      phase: grp.phase
    };
  }

  const beaconHaloMat = new THREE.MeshBasicMaterial({
    color: '#ffffff',
    transparent: true,
    opacity: 0.44,
    blending: THREE.AdditiveBlending,
    depthWrite: false
  });

  // Reusable build-time transform helpers (never allocated during update)
  const dummy = new THREE.Object3D();
  const dummyGate = new THREE.Object3D();
  const tmpMatrix = new THREE.Matrix4();
  const tmpColor = new THREE.Color();

  // ---------------------------------------------------------------------------
  // 1. GLOWING NEON STREET GRID & CONCENTRIC PLAZA RINGS (r < 16.5)
  // ---------------------------------------------------------------------------
  const plazaGroup = new THREE.Group();
  plazaGroup.name = 'LoopPlazaAndGrid';
  const centerY = getY(0, 0);

  // Central octagonal dais under Crown Tower
  const daisMesh = new THREE.Mesh(daisGeo, matConcreteDark);
  daisMesh.position.set(0, centerY + 0.06, 0);
  daisMesh.receiveShadow = true;
  plazaGroup.add(daisMesh);

  // Concentric glowing plaza rings
  for (let i = 0; i < PLAZA_RING_SPECS.length; i++) {
    const spec = PLAZA_RING_SPECS[i];
    const rMesh = new THREE.Mesh(ringGeos[i], spec.cyan ? matNeonCyan : matNeonTeal);
    rMesh.position.set(0, centerY + spec.yOff, 0);
    plazaGroup.add(rMesh);
  }

  // Stylized dark-slate promenade curb ring at the moat edge (r = 16.15)
  const curbMesh = new THREE.Mesh(curbGeo, matRoadPad);
  curbMesh.position.set(0, centerY + 0.025, 0);
  curbMesh.receiveShadow = true;
  plazaGroup.add(curbMesh);

  // Instanced glowing neon street grid strips + cardinal avenues
  // Build clipped segments inside r <= 15.2 so nothing overhangs the moat.
  const avenuePadTransforms = [];
  const cyanStrips = [];
  const amberStrips = [];

  // 4 cardinal avenues (N/S/E/W) connecting Crown Plaza to the 4 bridgeheads
  for (let i = 0; i < CARDINAL_ANGLES.length; i++) {
    const a = CARDINAL_ANGLES[i];
    const cos = Math.cos(a);
    const sin = Math.sin(a);
    const rStart = 3.2;
    const rEnd = 15.8;
    const len = rEnd - rStart;
    const rMid = (rStart + rEnd) * 0.5;
    const mx = cos * rMid;
    const mz = sin * rMid;
    const my = getY(mx, mz);

    // Asphalt avenue strip
    avenuePadTransforms.push({ x: mx, y: my + 0.03, z: mz, rotY: -a, sx: len, sz: 2.5 });

    // Dual neon curb lines flanking each cardinal avenue
    for (let s = 0; s < AVENUE_SIDE_OFFSETS.length; s++) {
      const off = AVENUE_SIDE_OFFSETS[s];
      const ox = mx - sin * off;
      const oz = mz + cos * off;
      cyanStrips.push({ x: ox, y: my + 0.055, z: oz, rotY: -a, sx: len, sz: 0.09 });
    }

    // Center dashed amber lane guide (3 dashes per avenue)
    for (let d = 0; d < 3; d++) {
      const dr = 5.0 + d * 3.6;
      const dx = cos * dr;
      const dz = sin * dr;
      amberStrips.push({
        x: dx,
        y: getY(dx, dz) + 0.055,
        z: dz,
        rotY: -a,
        sx: 1.5,
        sz: 0.07
      });
    }
  }

  // Orthogonal downtown street grid lines at x = ±3.8, ±7.6, ±11.4 and z = ±3.8, ±7.6, ±11.4
  const clipRadius = 15.05;
  for (let i = 0; i < GRID_OFFSETS.length; i++) {
    const coord = GRID_OFFSETS[i];
    const halfSpan = Math.sqrt(Math.max(0, clipRadius * clipRadius - coord * coord));
    if (halfSpan < 1.0) continue;

    // Horizontal (east-west) line at z = coord
    cyanStrips.push({
      x: 0,
      y: getY(0, coord) + 0.048,
      z: coord,
      rotY: 0,
      sx: halfSpan * 2,
      sz: 0.065
    });

    // Vertical (north-south) line at x = coord
    cyanStrips.push({
      x: coord,
      y: getY(coord, 0) + 0.048,
      z: 0,
      rotY: Math.PI / 2,
      sx: halfSpan * 2,
      sz: 0.065
    });
  }

  // InstancedMesh for cardinal avenue road pads (reuses hoisted unitBoxGeo)
  const avenueInst = new THREE.InstancedMesh(unitBoxGeo, matRoadPad, avenuePadTransforms.length);
  avenueInst.receiveShadow = true;
  for (let i = 0; i < avenuePadTransforms.length; i++) {
    const t = avenuePadTransforms[i];
    dummy.position.set(t.x, t.y, t.z);
    dummy.rotation.set(0, t.rotY, 0);
    dummy.scale.set(t.sx, 0.03, t.sz);
    dummy.updateMatrix();
    avenueInst.setMatrixAt(i, dummy.matrix);
  }
  plazaGroup.add(finalizeInstancedMesh(avenueInst));

  // Cyan & amber neon grid strips (2 draw calls total, reusing hoisted unitBoxGeo)
  const cyanStripInst = new THREE.InstancedMesh(unitBoxGeo, matNeonTeal, cyanStrips.length);
  for (let i = 0; i < cyanStrips.length; i++) {
    const s = cyanStrips[i];
    dummy.position.set(s.x, s.y, s.z);
    dummy.rotation.set(0, s.rotY, 0);
    dummy.scale.set(s.sx, 0.042, s.sz);
    dummy.updateMatrix();
    cyanStripInst.setMatrixAt(i, dummy.matrix);
  }
  plazaGroup.add(finalizeInstancedMesh(cyanStripInst));

  const amberStripInst = new THREE.InstancedMesh(unitBoxGeo, matNeonAmber, amberStrips.length);
  for (let i = 0; i < amberStrips.length; i++) {
    const s = amberStrips[i];
    dummy.position.set(s.x, s.y, s.z);
    dummy.rotation.set(0, s.rotY, 0);
    dummy.scale.set(s.sx, 0.042, s.sz);
    dummy.updateMatrix();
    amberStripInst.setMatrixAt(i, dummy.matrix);
  }
  plazaGroup.add(finalizeInstancedMesh(amberStripInst));

  group.add(plazaGroup);

  // ---------------------------------------------------------------------------
  // 2. FOUR FORTIFIED BRIDGEHEAD GATE ARCHES (N/W/S/E at r = 16.2) + SPOTLIGHTS
  // ---------------------------------------------------------------------------
  const gatesGroup = new THREE.Group();
  gatesGroup.name = 'BridgeheadGateArches';

  // Batch all 60 static structural gate meshes into 5 instanced draw calls
  const gateCount = GATE_DEFS.length;
  const gateConcreteInst = new THREE.InstancedMesh(unitBoxGeo, matConcreteDark, gateCount * 5);
  gateConcreteInst.castShadow = true;
  gateConcreteInst.receiveShadow = true;

  const gateArmorInst = new THREE.InstancedMesh(unitBoxGeo, matArmorSlate, gateCount * 3);
  gateArmorInst.castShadow = true;
  gateArmorInst.receiveShadow = true;

  const gateSteelCapInst = new THREE.InstancedMesh(unitBoxGeo, matSteelTrim, gateCount * 2);
  gateSteelCapInst.castShadow = true;

  const gateTurretBaseInst = new THREE.InstancedMesh(turretBaseGeo, matSteelTrim, gateCount * 2);
  const gateNeonInst = new THREE.InstancedMesh(unitBoxGeo, matNeonCyan, gateCount * 3);

  let concreteIdx = 0;
  let armorIdx = 0;
  let steelCapIdx = 0;
  let turretBaseIdx = 0;
  let neonIdx = 0;

  const spotlightPivots = [];

  for (let i = 0; i < gateCount; i++) {
    const def = GATE_DEFS[i];
    const gy = getY(def.x, def.z);
    const accentMat = gateAccentMats[i].mat;

    dummyGate.position.set(def.x, gy, def.z);
    dummyGate.rotation.set(0, def.rotY, 0);
    dummyGate.scale.set(1, 1, 1);
    dummyGate.updateMatrix();

    const gate = new THREE.Group();
    gate.name = def.name;
    gate.position.set(def.x, gy, def.z);
    gate.rotation.y = def.rotY;

    // Left & right armored pylons spanning the 3.6m bridge deck
    for (let s = 0; s < GATE_PYLON_SIDES.length; s++) {
      const sz = GATE_PYLON_SIDES[s];

      // Pylon base
      dummy.position.set(0, 0.55, sz);
      dummy.rotation.set(0, 0, 0);
      dummy.scale.set(1.35, 1.1, 1.35);
      dummy.updateMatrix();
      tmpMatrix.multiplyMatrices(dummyGate.matrix, dummy.matrix);
      gateConcreteInst.setMatrixAt(concreteIdx++, tmpMatrix);

      // Pylon shaft
      dummy.position.set(0, 2.45, sz);
      dummy.scale.set(0.95, 3.3, 0.95);
      dummy.updateMatrix();
      tmpMatrix.multiplyMatrices(dummyGate.matrix, dummy.matrix);
      gateArmorInst.setMatrixAt(armorIdx++, tmpMatrix);

      // Pylon cap
      dummy.position.set(0, 4.2, sz);
      dummy.scale.set(1.22, 0.42, 1.22);
      dummy.updateMatrix();
      tmpMatrix.multiplyMatrices(dummyGate.matrix, dummy.matrix);
      gateSteelCapInst.setMatrixAt(steelCapIdx++, tmpMatrix);

      // Angled defensive wing / jersey barrier flanking each pylon
      dummy.position.set(-0.35, 0.72, sz + Math.sign(sz) * 0.95);
      dummy.rotation.set(0, Math.sign(sz) * 0.48, 0);
      dummy.scale.set(1.45, 1.5, 0.55);
      dummy.updateMatrix();
      tmpMatrix.multiplyMatrices(dummyGate.matrix, dummy.matrix);
      gateConcreteInst.setMatrixAt(concreteIdx++, tmpMatrix);

      // Vertical cyan strip on outer pylon face
      dummy.position.set(0.49, 2.4, sz);
      dummy.rotation.set(0, 0, 0);
      dummy.scale.set(0.12, 2.2, 0.14);
      dummy.updateMatrix();
      tmpMatrix.multiplyMatrices(dummyGate.matrix, dummy.matrix);
      gateNeonInst.setMatrixAt(neonIdx++, tmpMatrix);

      // Spotlight turret base mounted atop each pylon cap
      dummy.position.set(0.15, 4.55, sz);
      dummy.scale.set(1, 1, 1);
      dummy.updateMatrix();
      tmpMatrix.multiplyMatrices(dummyGate.matrix, dummy.matrix);
      gateTurretBaseInst.setMatrixAt(turretBaseIdx++, tmpMatrix);

      // Animated searchlight pivot
      const pivot = new THREE.Group();
      pivot.position.set(0.15, 4.78, sz);

      const tHead = new THREE.Mesh(unitBoxGeo, matArmorSlate);
      tHead.scale.set(0.46, 0.32, 0.34);
      tHead.castShadow = true;
      pivot.add(tHead);

      const lens = new THREE.Mesh(lensGeo, matLampBulb);
      lens.position.set(0.24, 0, 0);
      pivot.add(lens);

      const outerCone = new THREE.Mesh(spotConeOuterGeo, matSpotlightCone);
      outerCone.position.set(0.26, 0, 0);
      pivot.add(outerCone);

      const innerCone = new THREE.Mesh(spotConeInnerGeo, matSpotlightCore);
      innerCone.position.set(0.26, 0, 0);
      pivot.add(innerCone);

      // Aim outward & downward across the moat bridge
      const basePitch = -0.34;
      const baseYaw = s === 0 ? 0.16 : -0.16;
      pivot.rotation.set(0, baseYaw, basePitch);
      gate.add(pivot);

      const sweepSpeed = 0.44 + (i % 2) * 0.09 + s * 0.04;
      spotlightPivots.push({
        pivot,
        baseYaw,
        basePitch,
        speed: sweepSpeed,
        phase: def.phase + s * 1.95,
        nodSpeed: sweepSpeed * 0.67,
        nodPhase: def.phase * 1.3 + s * 2.1,
        driftSpeed: 0.19 + (i % 2) * 0.03,
        driftPhase: def.phase * 0.7 + s * 1.1,
        yawAmp: 0.44,
        pitchAmp: 0.075
      });
    }

    // Overhead fortified lintel
    dummy.position.set(0, 4.18, 0);
    dummy.rotation.set(0, 0, 0);
    dummy.scale.set(1.05, 0.72, 5.4);
    dummy.updateMatrix();
    tmpMatrix.multiplyMatrices(dummyGate.matrix, dummy.matrix);
    gateArmorInst.setMatrixAt(armorIdx++, tmpMatrix);

    // Overhead crown beam
    dummy.position.set(0, 4.68, 0);
    dummy.scale.set(0.75, 0.36, 4.4);
    dummy.updateMatrix();
    tmpMatrix.multiplyMatrices(dummyGate.matrix, dummy.matrix);
    gateConcreteInst.setMatrixAt(concreteIdx++, tmpMatrix);

    // Glowing Loop cyan neon bar along the arch fascia
    dummy.position.set(0, 4.18, 0);
    dummy.scale.set(1.12, 0.14, 4.2);
    dummy.updateMatrix();
    tmpMatrix.multiplyMatrices(dummyGate.matrix, dummy.matrix);
    gateNeonInst.setMatrixAt(neonIdx++, tmpMatrix);

    // Biome-tinted directional beacon gems centered on the arch crown
    const chevron = new THREE.Mesh(unitOctaGeo, accentMat);
    chevron.position.set(0.45, 4.68, 0);
    chevron.scale.setScalar(0.26);
    gate.add(chevron);

    const chevronInner = new THREE.Mesh(unitOctaGeo, accentMat);
    chevronInner.position.set(-0.45, 4.68, 0);
    chevronInner.scale.setScalar(0.26);
    gate.add(chevronInner);

    gatesGroup.add(gate);
  }

  gatesGroup.add(
    finalizeInstancedMesh(gateConcreteInst),
    finalizeInstancedMesh(gateArmorInst),
    finalizeInstancedMesh(gateSteelCapInst),
    finalizeInstancedMesh(gateTurretBaseInst),
    finalizeInstancedMesh(gateNeonInst)
  );
  group.add(gatesGroup);

  // ---------------------------------------------------------------------------
  // 3. ROOFTOP BEACON LIGHTS ON DOWNTOWN TOWERS
  // ---------------------------------------------------------------------------
  const beaconsGroup = new THREE.Group();
  beaconsGroup.name = 'DowntownRooftopBeacons';

  const beaconCount = TOWER_BEACONS.length;
  const mastInst = new THREE.InstancedMesh(mastGeo, matSteelTrim, beaconCount);
  const haloInst = new THREE.InstancedMesh(haloGeo, beaconHaloMat, beaconCount);
  haloInst.frustumCulled = false;

  const animatedBeacons = new Array(beaconCount);

  for (let i = 0; i < beaconCount; i++) {
    const b = TOWER_BEACONS[i];
    const roofY = getY(b.x, b.z) + b.height;
    const mastH = b.spire ? 1.55 : 0.85;
    const bulbY = roofY + mastH + 0.15;

    // Instanced beacon mast
    dummy.position.set(b.x, roofY + mastH * 0.5, b.z);
    dummy.rotation.set(0, 0, 0);
    dummy.scale.set(b.scale * 0.8, mastH, b.scale * 0.8);
    dummy.updateMatrix();
    mastInst.setMatrixAt(i, dummy.matrix);

    // Instanced additive beacon halo (per-instance scale & glow color animated in update)
    dummy.position.set(b.x, bulbY, b.z);
    dummy.scale.setScalar(b.scale);
    dummy.updateMatrix();
    haloInst.setMatrixAt(i, dummy.matrix);

    tmpColor.set(b.color);
    haloInst.setColorAt(i, tmpColor);

    const bulbMat = beaconBulbMatByColor[b.color];
    const bulbBaseScale = b.scale * 0.24;
    const bulb = new THREE.Mesh(unitOctaGeo, bulbMat);
    bulb.position.set(b.x, bulbY, b.z);
    bulb.scale.setScalar(bulbBaseScale);
    beaconsGroup.add(bulb);

    let crownRing = null;
    if (b.spire) {
      crownRing = new THREE.Mesh(spireRingGeo, bulbMat);
      crownRing.position.set(b.x, roofY + mastH * 0.65, b.z);
      beaconsGroup.add(crownRing);
    }

    animatedBeacons[i] = {
      bulb,
      crownRing,
      baseScale: b.scale,
      bulbBaseScale,
      speed: b.speed,
      phase: b.phase,
      baseR: tmpColor.r,
      baseG: tmpColor.g,
      baseB: tmpColor.b
    };
  }

  if (THREE.DynamicDrawUsage !== undefined) {
    if (typeof haloInst.instanceMatrix.setUsage === 'function') {
      haloInst.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
    }
    if (haloInst.instanceColor && typeof haloInst.instanceColor.setUsage === 'function') {
      haloInst.instanceColor.setUsage(THREE.DynamicDrawUsage);
    }
  }
  haloInst.instanceMatrix.needsUpdate = true;
  if (haloInst.instanceColor) {
    haloInst.instanceColor.needsUpdate = true;
  }

  beaconsGroup.add(finalizeInstancedMesh(mastInst), haloInst);
  group.add(beaconsGroup);

  // ---------------------------------------------------------------------------
  // 4. STYLIZED STREETLAMP POSTS AROUND THE LOOP PERIMETER (Instanced)
  // ---------------------------------------------------------------------------
  const lampsGroup = new THREE.Group();
  lampsGroup.name = 'LoopPerimeterStreetlamps';

  const lampTransforms = [];
  const perimeterCount = 24;
  const perimeterRadius = 15.15;
  const bridgeClearanceAngle = 0.21; // Skip right in front of N/W/S/E bridge decks

  for (let i = 0; i < perimeterCount; i++) {
    const a = (i / perimeterCount) * Math.PI * 2;
    // Check angular distance to 0, PI/2, PI, 3*PI/2
    const modQuarter = Math.abs(((a + Math.PI / 4) % (Math.PI / 2)) - Math.PI / 4);
    if (modQuarter < bridgeClearanceAngle) continue;

    const lx = Math.cos(a) * perimeterRadius;
    const lz = Math.sin(a) * perimeterRadius;
    const ly = getY(lx, lz);
    // Point cantilever arm inward toward the Loop plaza
    lampTransforms.push({ x: lx, y: ly, z: lz, rotY: -a + Math.PI });
  }

  // Secondary inner boulevard lamps at r = 11.55 (8 diagonal positions, clear of towers)
  for (let i = 0; i < INNER_LAMP_ANGLES.length; i++) {
    const a = INNER_LAMP_ANGLES[i];
    const lx = Math.cos(a) * 11.55;
    const lz = Math.sin(a) * 11.55;
    const ly = getY(lx, lz);
    lampTransforms.push({ x: lx, y: ly, z: lz, rotY: -a + Math.PI });
  }

  const lampCount = lampTransforms.length;

  const plinthInst = new THREE.InstancedMesh(plinthGeo, matConcreteDark, lampCount);
  const poleInst = new THREE.InstancedMesh(poleGeo, matSteelTrim, lampCount);
  const armInst = new THREE.InstancedMesh(unitBoxGeo, matArmorSlate, lampCount);
  const hoodInst = new THREE.InstancedMesh(hoodGeo, matArmorSlate, lampCount);
  const lanternInst = new THREE.InstancedMesh(unitOctaGeo, matLampBulb, lampCount);
  const poolInst = new THREE.InstancedMesh(poolGeo, matLampPool, lampCount);

  poleInst.castShadow = true;

  for (let i = 0; i < lampCount; i++) {
    const l = lampTransforms[i];
    const cos = Math.cos(-l.rotY);
    const sin = Math.sin(-l.rotY);

    // Base plinth
    dummy.position.set(l.x, l.y + 0.17, l.z);
    dummy.rotation.set(0, l.rotY, 0);
    dummy.scale.set(1, 1, 1);
    dummy.updateMatrix();
    plinthInst.setMatrixAt(i, dummy.matrix);

    // Pole
    dummy.position.set(l.x, l.y + 1.48, l.z);
    dummy.updateMatrix();
    poleInst.setMatrixAt(i, dummy.matrix);

    // Cantilever arm extending inward (+X in local space)
    const armOff = 0.34;
    dummy.position.set(l.x + cos * armOff, l.y + 2.6, l.z + sin * armOff);
    dummy.rotation.set(0, l.rotY, 0.12);
    dummy.scale.set(0.75, 0.08, 0.1);
    dummy.updateMatrix();
    armInst.setMatrixAt(i, dummy.matrix);

    // Lamp hood
    const headOff = 0.64;
    const hx = l.x + cos * headOff;
    const hz = l.z + sin * headOff;
    dummy.position.set(hx, l.y + 2.62, hz);
    dummy.rotation.set(0, l.rotY, 0);
    dummy.scale.set(1, 1, 1);
    dummy.updateMatrix();
    hoodInst.setMatrixAt(i, dummy.matrix);

    // Glowing lantern head (reuses hoisted unitOctaGeo scaled to r = 0.13)
    dummy.position.set(hx, l.y + 2.46, hz);
    dummy.scale.setScalar(0.13);
    dummy.updateMatrix();
    lanternInst.setMatrixAt(i, dummy.matrix);

    // Ground light pool
    dummy.position.set(hx, getY(hx, hz) + 0.04, hz);
    dummy.rotation.set(0, 0, 0);
    dummy.scale.set(1, 1, 1);
    dummy.updateMatrix();
    poolInst.setMatrixAt(i, dummy.matrix);
  }

  lampsGroup.add(
    finalizeInstancedMesh(plinthInst),
    finalizeInstancedMesh(poleInst),
    finalizeInstancedMesh(armInst),
    finalizeInstancedMesh(hoodInst),
    finalizeInstancedMesh(lanternInst),
    finalizeInstancedMesh(poolInst)
  );
  group.add(lampsGroup);

  if (scene) {
    scene.add(group);
  }

  // ---------------------------------------------------------------------------
  // 5. ANIMATION UPDATE LOOP (Zero per-frame allocations, C² smooth easing)
  // ---------------------------------------------------------------------------
  const spotlightCount = spotlightPivots.length;
  const bulbGroupCount = beaconBulbMatGroups.length;
  const gateAccentCount = gateAccentMats.length;
  const haloMatrixArr = haloInst.instanceMatrix.array;
  const haloColorArr = haloInst.instanceColor ? haloInst.instanceColor.array : null;

  function update(t) {
    const time = typeof t === 'number' && Number.isFinite(t) ? t : 0;

    // 1. Silky searchlight sweeps over the moat & bridge decks
    //    Cubic-eased sine (1.5u - 0.5u^3) brings velocity & acceleration smoothly to 0
    //    at each sweep extreme for realistic motorized searchlight inertia.
    for (let i = 0; i < spotlightCount; i++) {
      const s = spotlightPivots[i];
      const rawYaw = Math.sin(time * s.speed + s.phase);
      const easedYaw = rawYaw * (1.5 - 0.5 * rawYaw * rawYaw);
      const drift = Math.sin(time * s.driftSpeed + s.driftPhase) * 0.08;

      const rawPitch = Math.sin(time * s.nodSpeed + s.nodPhase);
      const easedPitch = rawPitch * (1.5 - 0.5 * rawPitch * rawPitch);

      s.pivot.rotation.y = s.baseYaw + (easedYaw * 0.92 + drift) * s.yawAmp;
      s.pivot.rotation.z = s.basePitch + easedPitch * s.pitchAmp;
    }

    // Subtle atmospheric shimmer on shared volumetric spotlight beams
    const beamWave = 0.5 + 0.5 * Math.sin(time * 0.85);
    const beamSmooth = beamWave * beamWave * (3 - 2 * beamWave);
    matSpotlightCone.opacity = 0.115 + beamSmooth * 0.03;
    matSpotlightCore.opacity = 0.18 + beamSmooth * 0.04;

    // 2. Smooth staggered aviation beacon pulses (Hermite smoothstep, zero allocations)
    for (let i = 0; i < beaconCount; i++) {
      const b = animatedBeacons[i];
      const wave = 0.5 + 0.5 * Math.sin(time * b.speed + b.phase);
      const smooth = wave * wave * (3 - 2 * wave);

      // Update instanced halo uniform scale directly in Float32Array
      const hScale = b.baseScale * (0.9 + smooth * 0.34);
      const mOff = i * 16;
      haloMatrixArr[mOff] = hScale;
      haloMatrixArr[mOff + 5] = hScale;
      haloMatrixArr[mOff + 10] = hScale;

      // Update per-instance additive halo brightness directly in Float32Array
      if (haloColorArr) {
        const glowFactor = 0.32 + smooth * 0.68;
        const cOff = i * 3;
        haloColorArr[cOff] = b.baseR * glowFactor;
        haloColorArr[cOff + 1] = b.baseG * glowFactor;
        haloColorArr[cOff + 2] = b.baseB * glowFactor;
      }

      // Gentle synchronized bulb scale & rotation
      const bulbScale = b.bulbBaseScale * (0.94 + smooth * 0.12);
      b.bulb.scale.setScalar(bulbScale);
      b.bulb.rotation.y = time * 0.75 + b.phase;

      if (b.crownRing) {
        const rScale = 0.95 + smooth * 0.1;
        b.crownRing.scale.set(rScale, 1, rScale);
        b.crownRing.rotation.y = time * 0.45;
      }
    }
    haloInst.instanceMatrix.needsUpdate = true;
    if (haloInst.instanceColor) {
      haloInst.instanceColor.needsUpdate = true;
    }

    // Smooth color-grouped emissive breathing on shared beacon bulb materials
    for (let i = 0; i < bulbGroupCount; i++) {
      const grp = beaconBulbMatGroups[i];
      const w = 0.5 + 0.5 * Math.sin(time * grp.speed + grp.phase);
      const s = w * w * (3 - 2 * w);
      grp.mat.emissiveIntensity = 1.35 + s * 1.45;
    }

    // 3. Smooth breathing glow on plaza neon rings & gate directional accents
    const cyanWave = 0.5 + 0.5 * Math.sin(time * 1.15);
    const cyanSmooth = cyanWave * cyanWave * (3 - 2 * cyanWave);
    matNeonCyan.emissiveIntensity = 1.5 + cyanSmooth * 0.55;

    for (let i = 0; i < gateAccentCount; i++) {
      const g = gateAccentMats[i];
      const gw = 0.5 + 0.5 * Math.sin(time * 1.45 + g.phase);
      const gs = gw * gw * (3 - 2 * gw);
      g.mat.emissiveIntensity = 1.35 + gs * 0.85;
    }
  }

  // Initialize starting pose so frame 0 has smooth initial beam & beacon states
  update(0);

  return { group, update };
}
