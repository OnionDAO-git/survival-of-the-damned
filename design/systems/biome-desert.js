// Map Agent 6: Sunscorch Desert Polish + Animated Sand Ninjas & Oasis
// Zero-import procedural Three.js biome module (RuneScape / Magicka low-poly aesthetic)

export function buildDesertBiome(THREE, scene, terrainHeight) {
  const group = new THREE.Group();
  group.name = 'biome-desert';

  // Deterministic pseudo-random helper for repeatable organic placement
  let seed = 60421;
  function rand() {
    seed = (seed * 1664525 + 1013904223) >>> 0;
    return seed / 4294967296;
  }

  // ---------------------------------------------------------
  // 1. SHARED LOW-POLY MATERIALS
  // ---------------------------------------------------------
  const matTanCloth = new THREE.MeshStandardMaterial({
    color: '#d4a96a',
    roughness: 0.88,
    metalness: 0.04,
    flatShading: true
  });
  const matTanDark = new THREE.MeshStandardMaterial({
    color: '#a67b43',
    roughness: 0.9,
    metalness: 0.05,
    flatShading: true
  });
  const matWrapDark = new THREE.MeshStandardMaterial({
    color: '#2b211a',
    roughness: 0.92,
    metalness: 0.08,
    flatShading: true
  });
  const matFaceShadow = new THREE.MeshStandardMaterial({
    color: '#140f0c',
    roughness: 0.95,
    metalness: 0.02,
    flatShading: true
  });
  const matCrimson = new THREE.MeshStandardMaterial({
    color: '#c81e2b',
    emissive: '#450a0a',
    emissiveIntensity: 0.25,
    roughness: 0.72,
    metalness: 0.06,
    flatShading: true
  });
  const matAmberEye = new THREE.MeshStandardMaterial({
    color: '#fde68a',
    emissive: '#f59e0b',
    emissiveIntensity: 2.8,
    roughness: 0.15
  });
  const matBladeSteel = new THREE.MeshStandardMaterial({
    color: '#e2e8f0',
    emissive: '#94a3b8',
    emissiveIntensity: 0.22,
    roughness: 0.24,
    metalness: 0.82,
    flatShading: true
  });
  const matBronze = new THREE.MeshStandardMaterial({
    color: '#8c5a2b',
    roughness: 0.45,
    metalness: 0.65,
    flatShading: true
  });
  const matSandstoneA = new THREE.MeshStandardMaterial({
    color: '#c2834b',
    roughness: 0.92,
    metalness: 0.03,
    flatShading: true
  });
  const matSandstoneB = new THREE.MeshStandardMaterial({
    color: '#a36234',
    roughness: 0.94,
    metalness: 0.04,
    flatShading: true
  });
  const matSandstoneLight = new THREE.MeshStandardMaterial({
    color: '#d9a166',
    roughness: 0.88,
    metalness: 0.02,
    flatShading: true
  });
  const matDust = new THREE.MeshBasicMaterial({
    color: '#e5be7e',
    transparent: true,
    opacity: 0.45,
    depthWrite: false
  });

  // ---------------------------------------------------------
  // 2. SHIMMERING TURQUOISE OASIS LAGOON NEAR (-12, 31)
  // ---------------------------------------------------------
  const oasisCenter = { x: -12, z: 31 };
  const oasisBaseY = terrainHeight(oasisCenter.x, oasisCenter.z);
  const oasisGroup = new THREE.Group();
  oasisGroup.name = 'desert-oasis';
  oasisGroup.position.set(oasisCenter.x, oasisBaseY, oasisCenter.z);

  // Build organic low-poly lagoon contour shape
  function makeLagoonShape(radiusX, radiusZ, wobble, pts = 18) {
    const shape = new THREE.Shape();
    for (let i = 0; i < pts; i++) {
      const a = (i / pts) * Math.PI * 2;
      const rMod =
        1 +
        Math.sin(a * 2 + 0.6) * wobble +
        Math.cos(a * 3 - 0.9) * (wobble * 0.65);
      const px = Math.cos(a) * radiusX * rMod;
      const py = Math.sin(a) * radiusZ * rMod;
      if (i === 0) shape.moveTo(px, py);
      else shape.lineTo(px, py);
    }
    shape.closePath();
    return shape;
  }

  // Damp-sand & grassy oasis bank rim
  const bankGeo = new THREE.ExtrudeGeometry(makeLagoonShape(4.6, 3.6, 0.14, 18), {
    depth: 0.55,
    bevelEnabled: true,
    bevelThickness: 0.18,
    bevelSize: 0.35,
    bevelSegments: 1
  });
  bankGeo.rotateX(-Math.PI / 2);
  const bankMat = new THREE.MeshStandardMaterial({
    color: '#8f7242',
    roughness: 0.92,
    metalness: 0.04,
    flatShading: true
  });
  const bankMesh = new THREE.Mesh(bankGeo, bankMat);
  // Top cap sits at -0.61 + (0.55 + 0.18) = +0.12, skirt extends to -0.79 into dune
  bankMesh.position.y = -0.61;
  bankMesh.receiveShadow = true;
  oasisGroup.add(bankMesh);

  // Lush oasis moss ring hugging the water edge
  const mossGeo = new THREE.ShapeGeometry(makeLagoonShape(4.05, 3.15, 0.14, 18));
  mossGeo.rotateX(-Math.PI / 2);
  const mossMat = new THREE.MeshStandardMaterial({
    color: '#3f7d3a',
    roughness: 0.88,
    metalness: 0.02,
    flatShading: true
  });
  const mossMesh = new THREE.Mesh(mossGeo, mossMat);
  mossMesh.position.y = 0.16;
  mossMesh.receiveShadow = true;
  oasisGroup.add(mossMesh);

  // Shallow turquoise water plane
  const shallowWaterGeo = new THREE.ShapeGeometry(makeLagoonShape(3.55, 2.75, 0.14, 18));
  shallowWaterGeo.rotateX(-Math.PI / 2);
  const oasisWaterMat = new THREE.MeshStandardMaterial({
    color: '#2dd4bf',
    emissive: '#0d9488',
    emissiveIntensity: 0.62,
    roughness: 0.14,
    metalness: 0.35,
    transparent: true,
    opacity: 0.9
  });
  const shallowWater = new THREE.Mesh(shallowWaterGeo, oasisWaterMat);
  shallowWater.position.y = 0.22;
  oasisGroup.add(shallowWater);

  // Deeper teal-cerulean lagoon core
  const deepWaterGeo = new THREE.ShapeGeometry(makeLagoonShape(2.25, 1.7, 0.12, 14));
  deepWaterGeo.rotateX(-Math.PI / 2);
  const deepWaterMat = new THREE.MeshStandardMaterial({
    color: '#0891b2',
    emissive: '#0e7490',
    emissiveIntensity: 0.55,
    roughness: 0.1,
    metalness: 0.45,
    transparent: true,
    opacity: 0.88
  });
  const deepWater = new THREE.Mesh(deepWaterGeo, deepWaterMat);
  deepWater.position.y = 0.26;
  oasisGroup.add(deepWater);

  // Animated concentric shimmer rings on the oasis surface
  const oasisRipples = [];
  for (let i = 0; i < 3; i++) {
    const rMat = new THREE.MeshBasicMaterial({
      color: '#a7f3d0',
      transparent: true,
      opacity: 0.42,
      side: THREE.DoubleSide,
      depthWrite: false
    });
    const rGeo = new THREE.RingGeometry(0.65, 0.82, 18);
    rGeo.rotateX(-Math.PI / 2);
    const rMesh = new THREE.Mesh(rGeo, rMat);
    rMesh.position.set(
      (i - 1) * 0.7,
      0.29 + i * 0.006,
      (i % 2 === 0 ? -0.35 : 0.4)
    );
    oasisGroup.add(rMesh);
    oasisRipples.push({ mesh: rMesh, mat: rMat, phase: i * 2.1 });
  }

  // Floating turquoise-gold surface glint diamonds
  const oasisGlints = [];
  const glintGeo = new THREE.OctahedronGeometry(0.11, 0);
  const glintMat = new THREE.MeshBasicMaterial({
    color: '#ccfbf1',
    transparent: true,
    opacity: 0.85
  });
  for (let i = 0; i < 9; i++) {
    const a = (i / 9) * Math.PI * 2 + 0.3;
    const dist = 0.6 + (i % 3) * 0.72;
    const gx = Math.cos(a) * dist * 1.15;
    const gz = Math.sin(a) * dist * 0.85;
    const glint = new THREE.Mesh(glintGeo, glintMat.clone());
    glint.scale.set(1.2, 0.22, 1.2);
    glint.position.set(gx, 0.31, gz);
    oasisGroup.add(glint);
    oasisGlints.push({
      mesh: glint,
      baseX: gx,
      baseZ: gz,
      phase: i * 1.37
    });
  }

  // Shoreline reed tufts & smooth oasis stones (grounded to world terrain)
  const reedMat = new THREE.MeshStandardMaterial({
    color: '#4d7c0f',
    roughness: 0.85,
    flatShading: true
  });
  const reedTipMat = new THREE.MeshStandardMaterial({
    color: '#84cc16',
    roughness: 0.8,
    flatShading: true
  });
  const oasisReeds = [];
  for (let i = 0; i < 14; i++) {
    const a = (i / 14) * Math.PI * 2 + 0.15;
    const rx = oasisCenter.x + Math.cos(a) * (3.7 + rand() * 0.65);
    const rz = oasisCenter.z + Math.sin(a) * (2.9 + rand() * 0.55);
    const ry = terrainHeight(rx, rz);

    const tuft = new THREE.Group();
    tuft.position.set(rx, ry - 0.05, rz);
    const blades = 3 + Math.floor(rand() * 3);
    for (let b = 0; b < blades; b++) {
      const h = 0.65 + rand() * 0.55;
      const blade = new THREE.Mesh(
        new THREE.ConeGeometry(0.09, h, 4),
        b % 2 === 0 ? reedMat : reedTipMat
      );
      blade.position.set((rand() - 0.5) * 0.28, h * 0.5, (rand() - 0.5) * 0.28);
      blade.rotation.set((rand() - 0.5) * 0.35, rand() * Math.PI, (rand() - 0.5) * 0.35);
      blade.castShadow = true;
      tuft.add(blade);
    }
    group.add(tuft);
    oasisReeds.push({ group: tuft, phase: i * 0.85 });
  }

  // Smooth sun-bleached oasis pebbles along bank
  const pebbleGeo = new THREE.DodecahedronGeometry(0.32, 0);
  for (let i = 0; i < 10; i++) {
    const a = (i / 10) * Math.PI * 2 + 0.5;
    const px = oasisCenter.x + Math.cos(a) * (3.85 + rand() * 0.6);
    const pz = oasisCenter.z + Math.sin(a) * (3.0 + rand() * 0.5);
    const py = terrainHeight(px, pz);
    const pebble = new THREE.Mesh(
      pebbleGeo,
      i % 2 === 0 ? matSandstoneLight : matSandstoneA
    );
    pebble.scale.set(0.8 + rand() * 0.9, 0.45 + rand() * 0.3, 0.7 + rand() * 0.8);
    pebble.position.set(px, py + 0.06, pz);
    pebble.rotation.y = rand() * Math.PI * 2;
    pebble.castShadow = true;
    pebble.receiveShadow = true;
    group.add(pebble);
  }

  group.add(oasisGroup);

  // ---------------------------------------------------------
  // 3. FLICKERING FIRE BRAZIERS FLANKING THE PYRAMID ENTRANCE
  // ---------------------------------------------------------
  // Great Pyramid sits at (4, 44) with rotY = 0.25; north approach faces ~(2.5, 38)
  const brazierDefs = [
    { x: -0.3, z: 37.6, scale: 1.15, withLight: true },
    { x: 6.3, z: 39.2, scale: 1.15, withLight: true },
    { x: -2.1, z: 33.7, scale: 0.95, withLight: false },
    { x: 4.5, z: 35.3, scale: 0.95, withLight: false }
  ];

  const braziers = [];
  const matIron = new THREE.MeshStandardMaterial({
    color: '#2c221d',
    roughness: 0.55,
    metalness: 0.72,
    flatShading: true
  });
  const matEmberBed = new THREE.MeshStandardMaterial({
    color: '#9a3412',
    emissive: '#ea580c',
    emissiveIntensity: 2.1,
    roughness: 0.6,
    flatShading: true
  });

  brazierDefs.forEach((def, idx) => {
    const by = terrainHeight(def.x, def.z);
    const bGroup = new THREE.Group();
    bGroup.position.set(def.x, by, def.z);
    bGroup.scale.setScalar(def.scale);

    // Deep stepped sandstone plinth so it sits solidly on sloped dunes
    const plinthLow = new THREE.Mesh(
      new THREE.CylinderGeometry(0.75, 0.98, 0.9, 6),
      matSandstoneB
    );
    plinthLow.position.y = 0.15;
    plinthLow.castShadow = true;
    plinthLow.receiveShadow = true;
    bGroup.add(plinthLow);

    const plinthMid = new THREE.Mesh(
      new THREE.CylinderGeometry(0.5, 0.66, 0.95, 6),
      matSandstoneA
    );
    plinthMid.position.y = 0.95;
    plinthMid.castShadow = true;
    plinthMid.receiveShadow = true;
    bGroup.add(plinthMid);

    // Bronze collar ring
    const collar = new THREE.Mesh(
      new THREE.CylinderGeometry(0.62, 0.54, 0.2, 6),
      matBronze
    );
    collar.position.y = 1.48;
    bGroup.add(collar);

    // Flared dark-iron fire bowl
    const bowl = new THREE.Mesh(
      new THREE.CylinderGeometry(0.86, 0.42, 0.52, 8),
      matIron
    );
    bowl.position.y = 1.8;
    bowl.castShadow = true;
    bGroup.add(bowl);

    // Glowing coal/ember mound
    const embers = new THREE.Mesh(
      new THREE.DodecahedronGeometry(0.56, 0),
      matEmberBed
    );
    embers.scale.set(1.15, 0.42, 1.15);
    embers.position.y = 2.02;
    bGroup.add(embers);

    // Multi-layered stylized low-poly flame tongues
    const outerFlameMat = new THREE.MeshStandardMaterial({
      color: '#fb923c',
      emissive: '#ea580c',
      emissiveIntensity: 2.4,
      roughness: 0.3,
      transparent: true,
      opacity: 0.92,
      flatShading: true
    });
    const outerFlame = new THREE.Mesh(
      new THREE.ConeGeometry(0.54, 1.55, 6),
      outerFlameMat
    );
    outerFlame.position.y = 2.75;
    bGroup.add(outerFlame);

    const innerFlameMat = new THREE.MeshBasicMaterial({
      color: '#fef08a',
      transparent: true,
      opacity: 0.95
    });
    const innerFlame = new THREE.Mesh(
      new THREE.ConeGeometry(0.3, 1.1, 5),
      innerFlameMat
    );
    innerFlame.position.y = 2.58;
    bGroup.add(innerFlame);

    // Rising ember sparks
    const sparks = [];
    const sparkGeo = new THREE.OctahedronGeometry(0.075, 0);
    const sparkMat = new THREE.MeshBasicMaterial({ color: '#fde047' });
    for (let s = 0; s < 4; s++) {
      const spark = new THREE.Mesh(sparkGeo, sparkMat);
      bGroup.add(spark);
      sparks.push({
        mesh: spark,
        offset: s * 0.25 + idx * 0.19,
        angle: s * 1.65 + idx
      });
    }

    let light = null;
    if (def.withLight) {
      light = new THREE.PointLight('#ff8c2b', 22, 18, 1.8);
      light.position.y = 3.1;
      bGroup.add(light);
    }

    group.add(bGroup);
    braziers.push({
      outerFlame,
      outerFlameMat,
      innerFlame,
      sparks,
      light,
      phase: idx * 1.73
    });
  });

  // ---------------------------------------------------------
  // 4. SANDSTONE ROCK OUTCROPS & RUINED OBELISK SHARDS
  // ---------------------------------------------------------
  // Placed around the desert while keeping clear of Pyramid (4,44), Sphinx (-9,36), Oasis (-12,31)
  const outcropCoords = [
    { x: -16.5, z: 39.5, s: 1.35 },
    { x: -14.2, z: 45.2, s: 1.55 },
    { x: -5.5, z: 46.8, s: 1.25 },
    { x: 14.5, z: 45.8, s: 1.5 },
    { x: 16.8, z: 29.2, s: 1.3 },
    { x: 7.8, z: 28.5, s: 1.1 },
    { x: -6.8, z: 27.2, s: 1.15 },
    { x: 12.2, z: 39.5, s: 1.05 },
    { x: -17.2, z: 27.5, s: 1.2 },
    { x: 1.2, z: 31.2, s: 0.95 }
  ];

  const rockGeo = new THREE.DodecahedronGeometry(1.0, 0);
  const slabGeo = new THREE.CylinderGeometry(0.85, 1.15, 1.0, 6);

  outcropCoords.forEach((o, idx) => {
    const oGroup = new THREE.Group();
    const baseY = terrainHeight(o.x, o.z);
    oGroup.position.set(o.x, baseY, o.z);

    // Primary stepped sandstone mesa boulder
    const mainSlab = new THREE.Mesh(
      idx % 2 === 0 ? slabGeo : rockGeo,
      idx % 3 === 0 ? matSandstoneB : matSandstoneA
    );
    const sx = (1.1 + rand() * 0.7) * o.s;
    const sy = (0.75 + rand() * 0.65) * o.s;
    const sz = (1.0 + rand() * 0.65) * o.s;
    mainSlab.scale.set(sx, sy, sz);
    mainSlab.position.set(0, sy * 0.32 - 0.25, 0);
    mainSlab.rotation.set((rand() - 0.5) * 0.16, rand() * Math.PI * 2, (rand() - 0.5) * 0.16);
    mainSlab.castShadow = true;
    mainSlab.receiveShadow = true;
    oGroup.add(mainSlab);

    // Secondary flanking boulders grounded to local terrain
    const subCount = 2 + (idx % 2);
    for (let k = 0; k < subCount; k++) {
      const a = (k / subCount) * Math.PI * 2 + rand() * 0.9;
      const dist = (0.95 + rand() * 0.75) * o.s;
      const lx = Math.cos(a) * dist;
      const lz = Math.sin(a) * dist;
      const localDy = terrainHeight(o.x + lx, o.z + lz) - baseY;

      const sub = new THREE.Mesh(
        rockGeo,
        k % 2 === 0 ? matSandstoneLight : matSandstoneB
      );
      const rs = (0.45 + rand() * 0.45) * o.s;
      sub.scale.set(rs * 1.2, rs * 0.8, rs * 1.1);
      sub.position.set(lx, localDy + rs * 0.25 - 0.18, lz);
      sub.rotation.set(rand() * 0.4, rand() * Math.PI * 2, rand() * 0.4);
      sub.castShadow = true;
      sub.receiveShadow = true;
      oGroup.add(sub);
    }

    // Occasional tilted half-buried sandstone obelisk shard
    if (idx === 1 || idx === 3 || idx === 6) {
      const shard = new THREE.Mesh(
        new THREE.ConeGeometry(0.42 * o.s, 2.3 * o.s, 4),
        matSandstoneLight
      );
      shard.position.set(0.45 * o.s, 0.75 * o.s, -0.35 * o.s);
      shard.rotation.set(0.28, idx * 1.1, -0.22);
      shard.castShadow = true;
      shard.receiveShadow = true;
      oGroup.add(shard);
    }

    group.add(oGroup);
  });

  // ---------------------------------------------------------
  // 5. STYLIZED LOW-POLY SAND NINJAS (3 PATROLLING ASSASSINS)
  // ---------------------------------------------------------
  // Curved scimitar blade geometry shared across all twin blades
  const bladeShape = new THREE.Shape();
  bladeShape.moveTo(0, 0);
  bladeShape.lineTo(0.08, 0.02);
  bladeShape.quadraticCurveTo(0.22, 0.42, 0.06, 0.88);
  bladeShape.lineTo(-0.08, 1.02);
  bladeShape.quadraticCurveTo(0.08, 0.48, -0.03, 0.02);
  bladeShape.closePath();

  const scimitarBladeGeo = new THREE.ExtrudeGeometry(bladeShape, {
    depth: 0.04,
    bevelEnabled: false
  });
  scimitarBladeGeo.translate(0, 0, -0.02);

  function createCurvedBlade(mirrorSign) {
    const weapon = new THREE.Group();
    const grip = new THREE.Mesh(
      new THREE.CylinderGeometry(0.038, 0.042, 0.24, 5),
      matWrapDark
    );
    grip.position.y = -0.1;
    weapon.add(grip);

    const guard = new THREE.Mesh(
      new THREE.BoxGeometry(0.2, 0.055, 0.08),
      matBronze
    );
    guard.position.y = 0.02;
    weapon.add(guard);

    const blade = new THREE.Mesh(scimitarBladeGeo, matBladeSteel);
    blade.scale.set(mirrorSign, 1.05, 1);
    blade.position.y = 0.03;
    blade.castShadow = true;
    weapon.add(blade);

    return weapon;
  }

  function buildSandNinja(accentScale = 1.0) {
    const root = new THREE.Group();
    root.scale.setScalar(1.18 * accentScale);

    // Body rig container for forward sprint crouch & vertical bounce
    const rig = new THREE.Group();
    root.add(rig);

    // --- LEGS (hip pivots) ---
    function makeLeg(side) {
      const hip = new THREE.Group();
      hip.position.set(side * 0.2, 0.92, 0);

      const thigh = new THREE.Mesh(
        new THREE.CylinderGeometry(0.125, 0.105, 0.48, 6),
        matTanDark
      );
      thigh.position.y = -0.22;
      thigh.castShadow = true;
      hip.add(thigh);

      const knee = new THREE.Group();
      knee.position.y = -0.45;
      hip.add(knee);

      const shin = new THREE.Mesh(
        new THREE.CylinderGeometry(0.095, 0.08, 0.44, 6),
        matWrapDark
      );
      shin.position.y = -0.2;
      shin.castShadow = true;
      knee.add(shin);

      const boot = new THREE.Mesh(
        new THREE.BoxGeometry(0.18, 0.13, 0.3),
        matWrapDark
      );
      boot.position.set(0, -0.42, 0.06);
      boot.castShadow = true;
      knee.add(boot);

      return { hip, knee };
    }

    const leftLeg = makeLeg(-1);
    const rightLeg = makeLeg(1);
    rig.add(leftLeg.hip, rightLeg.hip);

    // --- TORSO & CRIMSON SASH ---
    const torsoGroup = new THREE.Group();
    torsoGroup.position.y = 0.95;
    rig.add(torsoGroup);

    // Desert-tan tunic waist skirt
    const skirt = new THREE.Mesh(
      new THREE.CylinderGeometry(0.24, 0.36, 0.38, 6),
      matTanCloth
    );
    skirt.position.y = -0.02;
    skirt.castShadow = true;
    torsoGroup.add(skirt);

    // Tapered heroic torso
    const chest = new THREE.Mesh(
      new THREE.CylinderGeometry(0.32, 0.23, 0.66, 6),
      matTanCloth
    );
    chest.position.y = 0.42;
    chest.castShadow = true;
    torsoGroup.add(chest);

    // Crimson waist sash belt
    const waistSash = new THREE.Mesh(
      new THREE.CylinderGeometry(0.265, 0.275, 0.18, 6),
      matCrimson
    );
    waistSash.position.y = 0.15;
    torsoGroup.add(waistSash);

    // Diagonal crimson bandolier sash across chest
    const chestSash = new THREE.Mesh(
      new THREE.BoxGeometry(0.14, 0.72, 0.52),
      matCrimson
    );
    chestSash.position.set(0, 0.44, 0.01);
    chestSash.rotation.z = 0.52;
    torsoGroup.add(chestSash);

    // Shoulder mantle / cowl collar
    const mantle = new THREE.Mesh(
      new THREE.CylinderGeometry(0.36, 0.42, 0.2, 6),
      matTanDark
    );
    mantle.position.y = 0.74;
    mantle.castShadow = true;
    torsoGroup.add(mantle);

    // Trailing crimson scarf tails (animated flutter behind assassin)
    const scarfPivot = new THREE.Group();
    scarfPivot.position.set(0, 0.68, -0.26);
    torsoGroup.add(scarfPivot);

    const scarfTailA = new THREE.Mesh(
      new THREE.BoxGeometry(0.18, 0.05, 0.85),
      matCrimson
    );
    scarfTailA.position.set(-0.07, -0.05, -0.4);
    scarfTailA.castShadow = true;
    scarfPivot.add(scarfTailA);

    const scarfTailB = new THREE.Mesh(
      new THREE.BoxGeometry(0.14, 0.04, 0.68),
      matCrimson
    );
    scarfTailB.position.set(0.09, -0.08, -0.32);
    scarfTailB.castShadow = true;
    scarfPivot.add(scarfTailB);

    // --- HOODED HEAD & GLOWING AMBER EYES ---
    const headGroup = new THREE.Group();
    headGroup.position.set(0, 0.96, 0.04);
    torsoGroup.add(headGroup);

    // Shadowed masked face core
    const faceMask = new THREE.Mesh(
      new THREE.DodecahedronGeometry(0.22, 0),
      matFaceShadow
    );
    faceMask.position.set(0, 0.05, 0.04);
    headGroup.add(faceMask);

    // Stylized Magicka/RuneScape pointed desert hood
    const hoodOuter = new THREE.Mesh(
      new THREE.ConeGeometry(0.33, 0.56, 6),
      matTanCloth
    );
    hoodOuter.position.set(0, 0.2, -0.05);
    hoodOuter.rotation.x = -0.32;
    hoodOuter.castShadow = true;
    headGroup.add(hoodOuter);

    const hoodCowl = new THREE.Mesh(
      new THREE.CylinderGeometry(0.26, 0.3, 0.24, 6),
      matTanDark
    );
    hoodCowl.position.set(0, -0.02, -0.02);
    headGroup.add(hoodCowl);

    // Crimson headband brow wrap
    const browWrap = new THREE.Mesh(
      new THREE.BoxGeometry(0.36, 0.07, 0.32),
      matCrimson
    );
    browWrap.position.set(0, 0.14, 0.05);
    headGroup.add(browWrap);

    // Glowing amber assassin eyes
    const eyeGeo = new THREE.BoxGeometry(0.09, 0.045, 0.05);
    const leftEye = new THREE.Mesh(eyeGeo, matAmberEye);
    leftEye.position.set(-0.085, 0.06, 0.23);
    leftEye.rotation.z = -0.18;
    headGroup.add(leftEye);

    const rightEye = new THREE.Mesh(eyeGeo, matAmberEye);
    rightEye.position.set(0.085, 0.06, 0.23);
    rightEye.rotation.z = 0.18;
    headGroup.add(rightEye);

    // --- ARMS & TWIN CURVED BLADES ---
    function makeArm(side) {
      const shoulder = new THREE.Group();
      shoulder.position.set(side * 0.38, 0.68, 0);

      const pauldron = new THREE.Mesh(
        new THREE.DodecahedronGeometry(0.14, 0),
        matTanDark
      );
      pauldron.scale.set(1.1, 0.75, 1.0);
      shoulder.add(pauldron);

      const upperArm = new THREE.Mesh(
        new THREE.CylinderGeometry(0.09, 0.08, 0.36, 6),
        matTanCloth
      );
      upperArm.position.y = -0.18;
      upperArm.castShadow = true;
      shoulder.add(upperArm);

      const forearm = new THREE.Group();
      forearm.position.y = -0.36;
      shoulder.add(forearm);

      const bracer = new THREE.Mesh(
        new THREE.CylinderGeometry(0.085, 0.07, 0.32, 6),
        matWrapDark
      );
      bracer.position.y = -0.15;
      bracer.castShadow = true;
      forearm.add(bracer);

      // Crimson wrist wrap
      const wristWrap = new THREE.Mesh(
        new THREE.CylinderGeometry(0.082, 0.082, 0.07, 6),
        matCrimson
      );
      wristWrap.position.y = -0.26;
      forearm.add(wristWrap);

      // Reverse-grip / forward-swept curved assassin scimitar
      const blade = createCurvedBlade(side);
      blade.position.set(0, -0.32, 0.04);
      blade.rotation.set(Math.PI * 0.42, side * 0.18, side * 0.22);
      forearm.add(blade);

      return { shoulder, forearm };
    }

    const leftArm = makeArm(-1);
    const rightArm = makeArm(1);
    torsoGroup.add(leftArm.shoulder, rightArm.shoulder);

    // Subtle trailing sand-kick dust puffs at heels
    const dustPuffs = [];
    const puffGeo = new THREE.DodecahedronGeometry(0.18, 0);
    for (let d = 0; d < 3; d++) {
      const puff = new THREE.Mesh(puffGeo, matDust.clone());
      root.add(puff);
      dustPuffs.push({ mesh: puff, offset: d / 3 });
    }

    group.add(root);

    return {
      root,
      rig,
      torsoGroup,
      headGroup,
      scarfPivot,
      scarfTailA,
      scarfTailB,
      leftLeg,
      rightLeg,
      leftArm,
      rightArm,
      dustPuffs
    };
  }

  // Smooth closed waypoint patrol loops around the Sphinx (-9, 36) and Great Pyramid (4, 44)
  // Strictly inside x: -18..18, z: 26..48
  const ninjaConfigs = [
    {
      // Ninja 1: Sphinx & Oasis perimeter stalker
      waypoints: [
        [-15.5, 35.5],
        [-10.0, 41.8],
        [-3.2, 39.2],
        [-4.5, 32.5],
        [-8.2, 27.6],
        [-15.8, 28.4]
      ],
      speed: 0.105,
      phaseOffset: 0.0,
      scale: 1.04
    },
    {
      // Ninja 2: Great Pyramid entrance & western flank sentinel
      waypoints: [
        [-3.2, 36.2],
        [1.8, 34.0],
        [9.8, 37.2],
        [12.8, 44.6],
        [5.6, 47.2],
        [-2.8, 44.5]
      ],
      speed: 0.095,
      phaseOffset: 0.34,
      scale: 1.0
    },
    {
      // Ninja 3: Wide eastern dune & south-ridge raider
      waypoints: [
        [1.5, 27.5],
        [11.2, 27.8],
        [16.8, 33.4],
        [16.2, 42.5],
        [10.8, 46.8],
        [7.4, 34.2]
      ],
      speed: 0.115,
      phaseOffset: 0.67,
      scale: 0.96
    }
  ];

  const ninjas = ninjaConfigs.map((cfg) => {
    const curve = new THREE.CatmullRomCurve3(
      cfg.waypoints.map(([x, z]) => new THREE.Vector3(x, 0, z)),
      true,
      'catmullrom',
      0.5
    );
    return {
      rigParts: buildSandNinja(cfg.scale),
      curve,
      speed: cfg.speed,
      phaseOffset: cfg.phaseOffset,
      posTmp: new THREE.Vector3(),
      aheadTmp: new THREE.Vector3()
    };
  });

  // ---------------------------------------------------------
  // 6. LOW-LYING WIND-BLOWN DESERT SAND MOTES
  // ---------------------------------------------------------
  const moteCount = 90;
  const motePos = new Float32Array(moteCount * 3);
  const moteSeeds = [];
  for (let i = 0; i < moteCount; i++) {
    const mx = -18 + rand() * 36;
    const mz = 26 + rand() * 22;
    const my = terrainHeight(mx, mz) + 0.4 + rand() * 2.6;
    motePos[i * 3] = mx;
    motePos[i * 3 + 1] = my;
    motePos[i * 3 + 2] = mz;
    moteSeeds.push({ baseX: mx, baseZ: mz, heightOff: 0.4 + rand() * 2.4, spd: 0.6 + rand() * 0.8, ph: rand() * Math.PI * 2 });
  }
  const moteGeo = new THREE.BufferGeometry();
  moteGeo.setAttribute('position', new THREE.BufferAttribute(motePos, 3));
  const motePoints = new THREE.Points(
    moteGeo,
    new THREE.PointsMaterial({
      color: '#f3d092',
      size: 0.28,
      transparent: true,
      opacity: 0.55,
      depthWrite: false
    })
  );
  group.add(motePoints);

  scene.add(group);

  // ---------------------------------------------------------
  // 7. ANIMATION UPDATE LOOP
  // ---------------------------------------------------------
  const ninjaTanPrev = new THREE.Vector3();
  const ninjaTanNext = new THREE.Vector3();

  function wrapAngle(a) {
    let r = (a + Math.PI) % (Math.PI * 2);
    if (r < 0) r += Math.PI * 2;
    return r - Math.PI;
  }

  function wrapUnit(u) {
    return ((u % 1) + 1) % 1;
  }

  function update(t) {
    // --- A. Sand Ninja crouched sprint patrols ---
    for (let i = 0; i < ninjas.length; i++) {
      const n = ninjas[i];
      const parts = n.rigParts;

      // Darting sprint cadence: smooth organic bursts + natural stride modulation
      const w1 = n.speed * Math.PI * 6;
      const w2 = 1.45 + i * 0.19;
      const p1 = n.phaseOffset * Math.PI * 6;
      const p2 = n.phaseOffset * 5.2 + 0.8;
      const a1 = 0.24;
      const a2 = 0.08;
      const speedMod = 1 + a1 * Math.cos(w1 * t + p1) + a2 * Math.cos(w2 * t + p2);
      const warpedT =
        t +
        (a1 / w1) * Math.sin(w1 * t + p1) +
        (a2 / w2) * Math.sin(w2 * t + p2);

      const u = wrapUnit(warpedT * n.speed + n.phaseOffset);
      const uAhead = wrapUnit(u + 0.012);

      n.curve.getPointAt(u, n.posTmp);
      n.curve.getPointAt(uAhead, n.aheadTmp);

      const wx = n.posTmp.x;
      const wz = n.posTmp.z;
      const wy = terrainHeight(wx, wz);

      parts.root.position.set(wx, wy, wz);

      const dx = n.aheadTmp.x - wx;
      const dz = n.aheadTmp.z - wz;
      const heading = Math.atan2(dx, dz);
      parts.root.rotation.y = heading;

      // Smooth curvature-based banking into turns (averaged over two lookahead spans)
      const du1 = 0.015;
      const du2 = 0.032;
      n.curve.getTangentAt(wrapUnit(u - du1), ninjaTanPrev);
      n.curve.getTangentAt(wrapUnit(u + du1), ninjaTanNext);
      const rate1 = wrapAngle(
        Math.atan2(ninjaTanNext.x, ninjaTanNext.z) - Math.atan2(ninjaTanPrev.x, ninjaTanPrev.z)
      ) / (2 * du1);

      n.curve.getTangentAt(wrapUnit(u - du2), ninjaTanPrev);
      n.curve.getTangentAt(wrapUnit(u + du2), ninjaTanNext);
      const rate2 = wrapAngle(
        Math.atan2(ninjaTanNext.x, ninjaTanNext.z) - Math.atan2(ninjaTanPrev.x, ninjaTanPrev.z)
      ) / (2 * du2);

      const turnRate = rate1 * 0.55 + rate2 * 0.45;
      const bank = -Math.tanh(turnRate * 0.09) * 0.28;
      const turnLook = Math.tanh(turnRate * 0.085) * 0.24;

      // Subtle dune slope pitch + agile lean into turns
      const stepLen = Math.hypot(dx, dz) || 1;
      const fx = dx / stepLen;
      const fz = dz / stepLen;
      const hFront = terrainHeight(wx + fx * 0.65, wz + fz * 0.65);
      const hBack = terrainHeight(wx - fx * 0.65, wz - fz * 0.65);
      const slopePitch = Math.max(-0.26, Math.min(0.26, -Math.atan2(hFront - hBack, 1.3) * 0.55));
      parts.rig.rotation.x = slopePitch;
      parts.rig.rotation.z = bank;

      // Quick crouched sprint cycle coupled to instantaneous speed
      const burstFactor = 0.85 + Math.max(0, speedMod - 0.85) * 0.85;
      const stride = warpedT * 13.5 + i * 2.1;
      const sSin = Math.sin(stride);
      const sCos = Math.cos(stride);
      const strideAmp = 0.9 + (speedMod - 1) * 0.35;

      // Crouched low center of gravity with snappy footfall hop & torso pitch/sway
      parts.rig.position.y = -0.14 + Math.abs(sSin) * 0.14 * strideAmp;
      parts.torsoGroup.rotation.x = 0.42 + Math.abs(sCos) * 0.08 * burstFactor + (speedMod - 1) * 0.14;
      parts.torsoGroup.rotation.y = sSin * 0.24 + turnLook * 0.2;
      parts.torsoGroup.rotation.z = -sSin * 0.08;

      // Head stays level, scans subtly, counter-rolls & looks ahead into turns
      parts.headGroup.rotation.x = -0.34 - (speedMod - 1) * 0.1 + Math.sin(stride * 2 - 0.4) * 0.04;
      parts.headGroup.rotation.y = turnLook * 0.85 - sSin * 0.15 + Math.sin(t * 1.6 + i * 2.3) * 0.08;
      parts.headGroup.rotation.z = -bank * 0.45 + Math.sin(stride) * 0.04;

      // Agile pumping legs with deep knee tuck
      parts.leftLeg.hip.rotation.x = sSin * 0.95 * strideAmp;
      parts.leftLeg.knee.rotation.x = Math.max(0, -sCos) * 1.15 * strideAmp + 0.2;

      parts.rightLeg.hip.rotation.x = -sSin * 0.95 * strideAmp;
      parts.rightLeg.knee.rotation.x = Math.max(0, sCos) * 1.15 * strideAmp + 0.2;

      // Swept-back assassin arms with twin blades slicing rhythmically
      parts.leftArm.shoulder.rotation.x = -sSin * 0.72 * strideAmp + 0.55;
      parts.leftArm.shoulder.rotation.z = -0.32 - Math.abs(sSin) * 0.14;
      parts.leftArm.forearm.rotation.x = -0.55 + sCos * 0.22;

      parts.rightArm.shoulder.rotation.x = sSin * 0.72 * strideAmp + 0.55;
      parts.rightArm.shoulder.rotation.z = 0.32 + Math.abs(sSin) * 0.14;
      parts.rightArm.forearm.rotation.x = -0.55 - sCos * 0.22;

      // Crimson scarf tails whipping in the desert wind & trailing into turns
      const scarfTurnBias = Math.tanh(turnRate * 0.08) * 0.26;
      parts.scarfPivot.rotation.x = 0.28 + (speedMod - 1) * 0.18 + Math.sin(t * 11 + i) * 0.14;
      parts.scarfTailA.rotation.y = scarfTurnBias + Math.sin(t * 14 + i * 1.7) * 0.28;
      parts.scarfTailB.rotation.y = scarfTurnBias * 1.15 + Math.cos(t * 15.5 + i * 2.3) * 0.32;

      // Heel sand-kick dust puffs
      for (let d = 0; d < parts.dustPuffs.length; d++) {
        const dp = parts.dustPuffs[d];
        const age = (warpedT * 2.6 + dp.offset + i * 0.31) % 1;
        dp.mesh.position.set(
          (d - 1) * 0.14,
          0.1 + age * 0.35,
          -0.25 - age * 0.95
        );
        const sc = 0.45 + age * 0.95;
        dp.mesh.scale.setScalar(sc);
        dp.mesh.material.opacity = (1 - age) * 0.38;
      }
    }

    // --- B. Brazier flame flicker & rising embers ---
    for (let i = 0; i < braziers.length; i++) {
      const b = braziers[i];
      const f1 = Math.sin(t * 11.2 + b.phase);
      const f2 = Math.cos(t * 17.6 + b.phase * 1.4);
      const flicker = 0.88 + f1 * 0.12 + f2 * 0.08;

      b.outerFlame.scale.set(
        0.92 + f2 * 0.1,
        0.86 + flicker * 0.28,
        0.92 - f1 * 0.1
      );
      b.outerFlame.rotation.y = t * 2.2 + b.phase;
      b.outerFlame.rotation.z = f1 * 0.12;
      b.outerFlameMat.emissiveIntensity = 2.0 + flicker * 0.9;

      b.innerFlame.scale.set(
        0.88 - f1 * 0.1,
        0.85 + f2 * 0.22,
        0.88 + f2 * 0.1
      );
      b.innerFlame.rotation.y = -t * 3.1 + b.phase;

      if (b.light) {
        b.light.intensity = 18 + f1 * 4.5 + f2 * 3.2;
      }

      for (let s = 0; s < b.sparks.length; s++) {
        const sp = b.sparks[s];
        const life = (t * 0.85 + sp.offset) % 1;
        const spiral = sp.angle + life * 4.2;
        const rad = 0.14 + life * 0.38;
        sp.mesh.position.set(
          Math.cos(spiral) * rad,
          2.25 + life * 1.95,
          Math.sin(spiral) * rad
        );
        const sScale = Math.sin(life * Math.PI) * 1.1;
        sp.mesh.scale.setScalar(Math.max(0.01, sScale));
      }
    }

    // --- C. Oasis turquoise lagoon shimmer & reed sway ---
    oasisWaterMat.emissiveIntensity = 0.56 + Math.sin(t * 2.4) * 0.14;
    deepWaterMat.emissiveIntensity = 0.48 + Math.cos(t * 1.9) * 0.12;

    for (let i = 0; i < oasisRipples.length; i++) {
      const rp = oasisRipples[i];
      const cycle = ((t * 0.42 + rp.phase * 0.33) % 1);
      const scale = 0.55 + cycle * 2.15;
      rp.mesh.scale.set(scale * 1.18, 1, scale * 0.92);
      rp.mat.opacity = Math.sin(cycle * Math.PI) * 0.45;
    }

    for (let i = 0; i < oasisGlints.length; i++) {
      const g = oasisGlints[i];
      const pulse = 0.5 + 0.5 * Math.sin(t * 3.6 + g.phase);
      g.mesh.position.x = g.baseX + Math.sin(t * 0.9 + g.phase) * 0.18;
      g.mesh.position.z = g.baseZ + Math.cos(t * 0.8 + g.phase) * 0.14;
      g.mesh.rotation.y = t * 1.2 + g.phase;
      g.mesh.material.opacity = 0.2 + pulse * 0.72;
      const gs = 0.7 + pulse * 0.75;
      g.mesh.scale.set(gs * 1.2, 0.22, gs * 1.2);
    }

    for (let i = 0; i < oasisReeds.length; i++) {
      const rd = oasisReeds[i];
      rd.group.rotation.z = Math.sin(t * 1.8 + rd.phase) * 0.08;
      rd.group.rotation.x = Math.cos(t * 1.4 + rd.phase) * 0.05;
    }

    // --- D. Drifting desert sand motes ---
    const mArr = moteGeo.attributes.position.array;
    for (let i = 0; i < moteCount; i++) {
      const ms = moteSeeds[i];
      const driftX = (((ms.baseX + 18 + t * ms.spd * 1.8) % 36) + 36) % 36 - 18;
      const driftZ = ms.baseZ + Math.sin(t * 0.7 + ms.ph) * 0.9;
      mArr[i * 3] = driftX;
      mArr[i * 3 + 1] = terrainHeight(driftX, driftZ) + ms.heightOff + Math.sin(t * 1.6 + ms.ph) * 0.25;
      mArr[i * 3 + 2] = driftZ;
    }
    moteGeo.attributes.position.needsUpdate = true;
  }

  // Initialize animated transforms at t = 0 so first frame is grounded
  update(0);

  return { group, update };
}
