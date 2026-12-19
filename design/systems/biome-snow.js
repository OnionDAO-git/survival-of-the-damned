// Map Agent 5: Snow / Whiteout Polish + Animated Polar Bears & Yetis
// Zero imports. Exports buildSnowBiome(THREE, scene, terrainHeight) -> { group, update(t) }

export function buildSnowBiome(THREE, scene, terrainHeight) {
  const group = new THREE.Group();
  group.name = 'biome-snow-polish';

  // ---------------------------------------------------------------------------
  // Shared Low-Poly RuneScape-Style Materials
  // ---------------------------------------------------------------------------
  const matPolarFur = new THREE.MeshStandardMaterial({
    color: '#f1f5f9',
    roughness: 0.85,
    metalness: 0.02,
    flatShading: true
  });
  const matPolarShade = new THREE.MeshStandardMaterial({
    color: '#dbeafe',
    roughness: 0.88,
    metalness: 0.02,
    flatShading: true
  });
  const matPolarSnout = new THREE.MeshStandardMaterial({
    color: '#cbd5e1',
    roughness: 0.82,
    metalness: 0.02,
    flatShading: true
  });
  const matDarkFeature = new THREE.MeshStandardMaterial({
    color: '#0f172a',
    roughness: 0.45,
    metalness: 0.1,
    flatShading: true
  });

  const matYetiFur = new THREE.MeshStandardMaterial({
    color: '#e2e8f0',
    roughness: 0.84,
    metalness: 0.04,
    flatShading: true
  });
  const matYetiBlueFur = new THREE.MeshStandardMaterial({
    color: '#93c5fd',
    roughness: 0.78,
    metalness: 0.06,
    flatShading: true
  });
  const matYetiSkin = new THREE.MeshStandardMaterial({
    color: '#475569',
    roughness: 0.72,
    metalness: 0.08,
    flatShading: true
  });
  const matYetiEye = new THREE.MeshStandardMaterial({
    color: '#a5f3fc',
    emissive: '#22d3ee',
    emissiveIntensity: 2.8,
    roughness: 0.15,
    flatShading: true
  });
  const matYetiFang = new THREE.MeshStandardMaterial({
    color: '#f8fafc',
    roughness: 0.35,
    flatShading: true
  });

  const matIceSpire = new THREE.MeshStandardMaterial({
    color: '#bae6fd',
    emissive: '#0284c7',
    emissiveIntensity: 0.42,
    roughness: 0.16,
    metalness: 0.18,
    transparent: true,
    opacity: 0.86,
    flatShading: true
  });
  const matIceBase = new THREE.MeshStandardMaterial({
    color: '#e0f2fe',
    roughness: 0.75,
    metalness: 0.05,
    flatShading: true
  });

  const matBeaconMetal = new THREE.MeshStandardMaterial({
    color: '#334155',
    roughness: 0.45,
    metalness: 0.65,
    flatShading: true
  });
  const matBeaconTrim = new THREE.MeshStandardMaterial({
    color: '#94a3b8',
    roughness: 0.38,
    metalness: 0.5,
    flatShading: true
  });

  // Helper to create and attach a shadow-casting low-poly mesh
  function addPart(parent, geo, mat, pos, rot, scale) {
    const mesh = new THREE.Mesh(geo, mat);
    if (pos) mesh.position.set(pos[0], pos[1], pos[2]);
    if (rot) mesh.rotation.set(rot[0], rot[1], rot[2]);
    if (scale) mesh.scale.set(scale[0], scale[1], scale[2]);
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    parent.add(mesh);
    return mesh;
  }

  // Clamp coordinates strictly inside the North Snow shelf
  function clampShelf(x, z) {
    return [
      Math.max(-20, Math.min(20, x)),
      Math.max(-50, Math.min(-26, z))
    ];
  }

  // ---------------------------------------------------------------------------
  // 1. POLAR BEARS (2x) — Broad-Shouldered Ivory Quadrupeds
  // ---------------------------------------------------------------------------
  function createPolarBear(scaleFactor) {
    const root = new THREE.Group();
    root.rotation.order = 'YXZ';
    const body = new THREE.Group();
    body.position.y = 1.05;
    root.add(body);

    // Broad muscular shoulder hump & chest (front = +Z)
    addPart(body, new THREE.DodecahedronGeometry(0.76, 0), matPolarFur, [0, 0.22, 0.52], [0.1, 0, 0], [1.08, 0.96, 1.0]);
    // Main barrel torso
    addPart(body, new THREE.BoxGeometry(1.18, 0.92, 1.55), matPolarFur, [0, 0.08, -0.05]);
    // Lower underbelly shade
    addPart(body, new THREE.BoxGeometry(1.02, 0.36, 1.38), matPolarShade, [0, -0.26, -0.05]);
    // Rounded haunches / rump
    addPart(body, new THREE.DodecahedronGeometry(0.66, 0), matPolarFur, [0, 0.1, -0.78], [0, 0.2, 0], [1.02, 0.92, 0.96]);
    // Stubby tail
    addPart(body, new THREE.BoxGeometry(0.24, 0.24, 0.28), matPolarShade, [0, 0.22, -1.32], [-0.35, 0, 0]);

    // Neck & Head Group (pivots for lumbering sway)
    const headGroup = new THREE.Group();
    headGroup.position.set(0, 0.32, 0.98);
    body.add(headGroup);

    // Thick neck
    addPart(headGroup, new THREE.BoxGeometry(0.74, 0.64, 0.55), matPolarFur, [0, -0.06, 0.06], [0.18, 0, 0]);
    // Skull
    addPart(headGroup, new THREE.BoxGeometry(0.68, 0.56, 0.72), matPolarFur, [0, 0.04, 0.44]);
    // Chunky elongated snout
    addPart(headGroup, new THREE.BoxGeometry(0.42, 0.34, 0.52), matPolarSnout, [0, -0.07, 0.88]);
    // Lower jaw
    addPart(headGroup, new THREE.BoxGeometry(0.34, 0.16, 0.42), matPolarShade, [0, -0.24, 0.82]);
    // Black nose tip
    addPart(headGroup, new THREE.BoxGeometry(0.2, 0.14, 0.14), matDarkFeature, [0, 0.0, 1.14]);
    // Rounded ears
    addPart(headGroup, new THREE.BoxGeometry(0.18, 0.18, 0.14), matPolarShade, [-0.26, 0.34, 0.32], [0, 0, 0.2]);
    addPart(headGroup, new THREE.BoxGeometry(0.18, 0.18, 0.14), matPolarShade, [0.26, 0.34, 0.32], [0, 0, -0.2]);
    // Dark eyes
    addPart(headGroup, new THREE.BoxGeometry(0.08, 0.09, 0.08), matDarkFeature, [-0.28, 0.11, 0.74]);
    addPart(headGroup, new THREE.BoxGeometry(0.08, 0.09, 0.08), matDarkFeature, [0.28, 0.11, 0.74]);

    // 4 Chunky Legs with shoulder/hip pivots
    function makeBearLeg(x, z, isFront) {
      const pivot = new THREE.Group();
      pivot.position.set(x, 0.92, z);
      root.add(pivot);

      const upperW = isFront ? 0.44 : 0.46;
      const upperD = isFront ? 0.46 : 0.52;
      // Upper leg
      addPart(pivot, new THREE.BoxGeometry(upperW, 0.52, upperD), matPolarFur, [0, -0.22, 0]);
      // Lower leg
      addPart(pivot, new THREE.BoxGeometry(0.36, 0.44, 0.38), matPolarShade, [0, -0.62, 0.03]);
      // Chunky paw
      addPart(pivot, new THREE.BoxGeometry(0.42, 0.2, 0.52), matPolarSnout, [0, -0.82, 0.1]);
      // 3 dark claws
      for (let c = -1; c <= 1; c++) {
        addPart(pivot, new THREE.BoxGeometry(0.07, 0.09, 0.14), matDarkFeature, [c * 0.12, -0.86, 0.36]);
      }
      return pivot;
    }

    const legs = {
      fl: makeBearLeg(-0.48, 0.62, true),
      fr: makeBearLeg(0.48, 0.62, true),
      bl: makeBearLeg(-0.46, -0.68, false),
      br: makeBearLeg(0.46, -0.68, false)
    };

    root.scale.setScalar(scaleFactor);
    return { root, body, headGroup, legs };
  }

  // ---------------------------------------------------------------------------
  // 2. YETIS (2x) — Towering Icy-White / Pale-Blue Hulking Bipeds
  // ---------------------------------------------------------------------------
  function createYeti(scaleFactor) {
    const root = new THREE.Group();
    root.rotation.order = 'YXZ';

    // Pelvis / Waist anchor
    const pelvis = new THREE.Group();
    pelvis.position.y = 1.38;
    root.add(pelvis);

    addPart(pelvis, new THREE.BoxGeometry(1.16, 0.54, 0.82), matYetiBlueFur, [0, 0, 0]);

    // Hulking Upper Torso
    const torso = new THREE.Group();
    torso.position.set(0, 0.32, 0.06);
    pelvis.add(torso);

    // Massive broad chest
    addPart(torso, new THREE.BoxGeometry(1.78, 1.24, 1.08), matYetiFur, [0, 0.68, 0.06]);
    // Hunched pale-blue shoulder mantle
    addPart(torso, new THREE.DodecahedronGeometry(0.86, 0), matYetiBlueFur, [-0.62, 1.12, -0.02], [0.2, 0.3, 0.25], [0.9, 0.78, 0.85]);
    addPart(torso, new THREE.DodecahedronGeometry(0.86, 0), matYetiBlueFur, [0.62, 1.12, -0.02], [0.2, -0.3, -0.25], [0.9, 0.78, 0.85]);
    // Center fur mane hump
    addPart(torso, new THREE.DodecahedronGeometry(0.74, 0), matYetiFur, [0, 1.28, -0.14], [0, 0, 0], [1.15, 0.82, 0.88]);
    // Glacial back-ridge ice shards (iconic silhouette)
    addPart(torso, new THREE.ConeGeometry(0.22, 0.78, 5), matIceSpire, [-0.42, 1.56, -0.36], [-0.42, 0.2, 0.25]);
    addPart(torso, new THREE.ConeGeometry(0.26, 0.96, 5), matIceSpire, [0, 1.68, -0.44], [-0.48, 0, 0]);
    addPart(torso, new THREE.ConeGeometry(0.22, 0.78, 5), matIceSpire, [0.42, 1.56, -0.36], [-0.42, -0.2, -0.25]);

    // Head Group
    const headGroup = new THREE.Group();
    headGroup.position.set(0, 1.36, 0.42);
    torso.add(headGroup);

    // Shaggy icy crown
    addPart(headGroup, new THREE.DodecahedronGeometry(0.56, 0), matYetiFur, [0, 0.22, -0.04], [0, 0.4, 0], [1.05, 0.92, 1.0]);
    // Slate-blue face plate & heavy brow
    addPart(headGroup, new THREE.BoxGeometry(0.72, 0.56, 0.46), matYetiSkin, [0, 0.04, 0.22]);
    addPart(headGroup, new THREE.BoxGeometry(0.8, 0.2, 0.32), matYetiBlueFur, [0, 0.26, 0.36], [0.15, 0, 0]);
    // Snarling jaw & fangs
    addPart(headGroup, new THREE.BoxGeometry(0.56, 0.24, 0.36), matYetiSkin, [0, -0.22, 0.28]);
    addPart(headGroup, new THREE.ConeGeometry(0.06, 0.18, 4), matYetiFang, [-0.16, -0.1, 0.44], [0, 0, 0]);
    addPart(headGroup, new THREE.ConeGeometry(0.06, 0.18, 4), matYetiFang, [0.16, -0.1, 0.44], [0, 0, 0]);
    // Glowing Cyan Eyes
    addPart(headGroup, new THREE.BoxGeometry(0.16, 0.1, 0.1), matYetiEye, [-0.19, 0.12, 0.44]);
    addPart(headGroup, new THREE.BoxGeometry(0.16, 0.1, 0.1), matYetiEye, [0.19, 0.12, 0.44]);

    // Massive Arms (long hulking reach)
    function makeYetiArm(side) {
      const pivot = new THREE.Group();
      pivot.position.set(side * 1.14, 1.08, 0.06);
      torso.add(pivot);

      // Huge upper arm
      addPart(pivot, new THREE.BoxGeometry(0.56, 0.92, 0.58), matYetiFur, [side * 0.08, -0.42, 0], [0, 0, side * -0.08]);
      // Oversized forearm
      addPart(pivot, new THREE.BoxGeometry(0.64, 0.98, 0.66), matYetiBlueFur, [side * 0.14, -1.24, 0.14], [-0.22, 0, 0]);
      // Enormous slate-blue fist / knuckles
      addPart(pivot, new THREE.BoxGeometry(0.68, 0.52, 0.72), matYetiSkin, [side * 0.14, -1.78, 0.26]);
      // Frosty knuckle claws
      for (let c = -1; c <= 1; c++) {
        addPart(pivot, new THREE.ConeGeometry(0.07, 0.22, 4), matIceSpire, [side * 0.14 + c * 0.18, -2.02, 0.46], [Math.PI * 0.85, 0, 0]);
      }
      return pivot;
    }

    const leftArm = makeYetiArm(-1);
    const rightArm = makeYetiArm(1);

    // Sturdy Stomping Legs
    function makeYetiLeg(side) {
      const pivot = new THREE.Group();
      pivot.position.set(side * 0.46, 1.32, 0);
      root.add(pivot);

      // Thick thigh
      addPart(pivot, new THREE.BoxGeometry(0.54, 0.72, 0.58), matYetiFur, [0, -0.34, 0]);
      // Lower leg
      addPart(pivot, new THREE.BoxGeometry(0.48, 0.62, 0.52), matYetiBlueFur, [0, -0.92, -0.02]);
      // Wide snow-stomping foot
      addPart(pivot, new THREE.BoxGeometry(0.58, 0.26, 0.82), matYetiSkin, [0, -1.22, 0.14]);
      return pivot;
    }

    const leftLeg = makeYetiLeg(-1);
    const rightLeg = makeYetiLeg(1);

    root.scale.setScalar(scaleFactor);
    return { root, pelvis, torso, headGroup, leftArm, rightArm, leftLeg, rightLeg };
  }

  // ---------------------------------------------------------------------------
  // 3. CREATURE PATROL ROUTES (strictly inside x: -20..20, z: -26..-50)
  // ---------------------------------------------------------------------------
  function buildPatrolCurve(pointsXZ) {
    const pts = pointsXZ.map(([x, z]) => {
      const [cx, cz] = clampShelf(x, z);
      return new THREE.Vector3(cx, 0, cz);
    });
    return new THREE.CatmullRomCurve3(pts, true, 'centripetal');
  }

  const polarBears = [
    {
      rig: createPolarBear(1.12),
      curve: buildPatrolCurve([
        [-17, -30], [-14, -36], [-18, -42], [-12, -45], [-8, -40], [-9, -35], [-15, -28]
      ]),
      speed: 0.028,
      phase: 0.08,
      strideFreq: 4.8
    },
    {
      rig: createPolarBear(1.04),
      curve: buildPatrolCurve([
        [10, -28], [16, -30], [18, -36], [15, -40], [10, -37], [11, -31]
      ]),
      speed: 0.032,
      phase: 0.55,
      strideFreq: 5.1
    }
  ];

  polarBears.forEach((b) => group.add(b.rig.root));

  // Yetis patrol near the Arctic Radome (-4, -38) & Crevasses (0, -45) / (11, -43)
  const yetis = [
    {
      rig: createYeti(1.08),
      curve: buildPatrolCurve([
        [-9, -41], [-5, -46], [2, -48], [4, -41], [0, -35], [-6, -33]
      ]),
      speed: 0.024,
      phase: 0.15,
      strideFreq: 3.6
    },
    {
      rig: createYeti(1.16),
      curve: buildPatrolCurve([
        [5, -42], [9, -48], [15, -46], [14, -40], [9, -39], [6, -40]
      ]),
      speed: 0.022,
      phase: 0.62,
      strideFreq: 3.3
    }
  ];

  yetis.forEach((y) => group.add(y.rig.root));

  // ---------------------------------------------------------------------------
  // 4. GLOWING CYAN DISTRESS BEACON FLARES AT THE ARCTIC STATION
  // ---------------------------------------------------------------------------
  const beacons = [];

  function createDistressBeacon(x, z, mastHeight, hasPointLight, phaseOffset) {
    const [bx, bz] = clampShelf(x, z);
    const by = terrainHeight(bx, bz);
    const beaconGroup = new THREE.Group();
    beaconGroup.position.set(bx, by, bz);

    // Snow-anchored tripod / armored base
    addPart(beaconGroup, new THREE.CylinderGeometry(0.42, 0.62, 0.45, 6), matBeaconMetal, [0, 0.15, 0]);
    for (let i = 0; i < 3; i++) {
      const a = (i / 3) * Math.PI * 2;
      addPart(
        beaconGroup,
        new THREE.BoxGeometry(0.14, 0.72, 0.14),
        matBeaconTrim,
        [Math.cos(a) * 0.42, 0.32, Math.sin(a) * 0.42],
        [Math.sin(a) * 0.32, 0, -Math.cos(a) * 0.32]
      );
    }

    // Vertical antenna mast
    addPart(beaconGroup, new THREE.CylinderGeometry(0.08, 0.14, mastHeight, 6), matBeaconMetal, [0, mastHeight * 0.5 + 0.2, 0]);
    // Crossbar comms fins
    addPart(beaconGroup, new THREE.BoxGeometry(0.85, 0.08, 0.14), matBeaconTrim, [0, mastHeight * 0.72, 0]);
    addPart(beaconGroup, new THREE.BoxGeometry(0.14, 0.08, 0.85), matBeaconTrim, [0, mastHeight * 0.72, 0]);

    // Glowing cyan distress beacon emitter core
    const emitterMat = new THREE.MeshStandardMaterial({
      color: '#a5f3fc',
      emissive: '#06b6d4',
      emissiveIntensity: 3.2,
      roughness: 0.15,
      flatShading: true
    });
    const emitterY = mastHeight + 0.32;
    const emitter = new THREE.Mesh(new THREE.OctahedronGeometry(0.32, 0), emitterMat);
    emitter.position.set(0, emitterY, 0);
    beaconGroup.add(emitter);

    // Expanding distress pulse ring
    const ringMat = new THREE.MeshBasicMaterial({
      color: '#38bdf8',
      transparent: true,
      opacity: 0.65,
      side: THREE.DoubleSide,
      depthWrite: false
    });
    const ring = new THREE.Mesh(new THREE.RingGeometry(0.36, 0.52, 16), ringMat);
    ring.rotation.x = -Math.PI / 2;
    ring.position.set(0, emitterY, 0);
    beaconGroup.add(ring);

    // Vertical flare glow beam
    const flareMat = new THREE.MeshBasicMaterial({
      color: '#22d3ee',
      transparent: true,
      opacity: 0.24,
      side: THREE.DoubleSide,
      depthWrite: false
    });
    const flareH = mastHeight * 1.45 + 2.2;
    const flareCone = new THREE.Mesh(new THREE.CylinderGeometry(0.65, 0.14, flareH, 8, 1, true), flareMat);
    flareCone.position.set(0, emitterY + flareH * 0.5, 0);
    beaconGroup.add(flareCone);

    let pointLight = null;
    if (hasPointLight) {
      pointLight = new THREE.PointLight('#22d3ee', 26, 22, 1.6);
      pointLight.position.set(0, emitterY + 0.2, 0);
      beaconGroup.add(pointLight);
    }

    group.add(beaconGroup);
    beacons.push({
      emitter,
      emitterMat,
      ring,
      ringMat,
      flareCone,
      flareMat,
      pointLight,
      phaseOffset
    });
  }

  // Primary Arctic Radome distress mast + Eastern & Western Habitat beacons
  createDistressBeacon(-1.2, -35.4, 4.4, true, 0.0);
  createDistressBeacon(8.5, -32.2, 3.1, false, 1.9);
  createDistressBeacon(-13.4, -30.6, 2.9, false, 3.7);

  // Grounded snow-flare canisters along the Arctic Station perimeter
  const groundFlares = [
    [-6.6, -34.4, 0.8],
    [2.4, -35.8, 2.6]
  ];
  groundFlares.forEach(([fx, fz, ph]) => {
    const [cx, cz] = clampShelf(fx, fz);
    const fy = terrainHeight(cx, cz);
    const fGroup = new THREE.Group();
    fGroup.position.set(cx, fy, cz);

    addPart(fGroup, new THREE.CylinderGeometry(0.14, 0.18, 0.52, 6), matBeaconMetal, [0, 0.22, 0], [0.12, 0, -0.08]);

    const emitterMat = new THREE.MeshStandardMaterial({
      color: '#cffafe',
      emissive: '#22d3ee',
      emissiveIntensity: 3.0,
      roughness: 0.2,
      flatShading: true
    });
    const emitter = new THREE.Mesh(new THREE.OctahedronGeometry(0.18, 0), emitterMat);
    emitter.position.set(0.02, 0.54, 0.02);
    fGroup.add(emitter);

    const ringMat = new THREE.MeshBasicMaterial({
      color: '#67e8f9',
      transparent: true,
      opacity: 0.5,
      side: THREE.DoubleSide,
      depthWrite: false
    });
    const ring = new THREE.Mesh(new THREE.RingGeometry(0.22, 0.34, 12), ringMat);
    ring.rotation.x = -Math.PI / 2;
    ring.position.set(0.02, 0.54, 0.02);
    fGroup.add(ring);

    const flareMat = new THREE.MeshBasicMaterial({
      color: '#38bdf8',
      transparent: true,
      opacity: 0.22,
      side: THREE.DoubleSide,
      depthWrite: false
    });
    const flareCone = new THREE.Mesh(new THREE.CylinderGeometry(0.38, 0.08, 2.6, 7, 1, true), flareMat);
    flareCone.position.set(0.02, 1.85, 0.02);
    fGroup.add(flareCone);

    group.add(fGroup);
    beacons.push({
      emitter,
      emitterMat,
      ring,
      ringMat,
      flareCone,
      flareMat,
      pointLight: null,
      phaseOffset: ph
    });
  });

  // ---------------------------------------------------------------------------
  // 5. CRYSTALLINE ICE SPIRES (Grounded via terrainHeight)
  // ---------------------------------------------------------------------------
  const spireSpecs = [
    [-16.5, -28.5, 3.8, 0.3],
    [-19.2, -39.5, 4.9, 1.1],
    [-11.5, -47.2, 5.4, 2.0],
    [-3.2, -48.6, 4.6, 0.7],
    [4.4, -47.5, 5.1, 1.6],
    [15.6, -45.2, 4.8, 2.5],
    [18.5, -36.8, 4.2, 0.9],
    [17.2, -28.2, 3.5, 1.8],
    [2.6, -27.8, 3.2, 2.9],
    [-7.2, -27.2, 3.4, 0.4],
    [11.2, -38.8, 3.9, 1.3]
  ];

  spireSpecs.forEach(([sx, sz, h, yaw], idx) => {
    const [cx, cz] = clampShelf(sx, sz);
    const sy = terrainHeight(cx, cz);
    const cluster = new THREE.Group();
    cluster.position.set(cx, sy - 0.22, cz);
    cluster.rotation.y = yaw;

    // Frosted snow-ice collar
    addPart(cluster, new THREE.DodecahedronGeometry(0.95, 0), matIceBase, [0, 0.12, 0], [0, idx * 0.7, 0], [1.25, 0.42, 1.15]);

    // Primary towering crystal spire
    addPart(
      cluster,
      new THREE.ConeGeometry(0.58, h, 5),
      matIceSpire,
      [0, h * 0.5, 0],
      [(idx % 2 === 0 ? 1 : -1) * 0.08, idx * 0.5, 0.06]
    );

    // Secondary angled crystal shards
    const shardCount = 2 + (idx % 2);
    for (let s = 0; s < shardCount; s++) {
      const ang = (s / shardCount) * Math.PI * 2 + 0.5;
      const sh = h * (0.48 + (s % 2) * 0.16);
      const dist = 0.52 + s * 0.08;
      addPart(
        cluster,
        new THREE.ConeGeometry(0.32, sh, 5),
        matIceSpire,
        [Math.cos(ang) * dist, sh * 0.44, Math.sin(ang) * dist],
        [Math.sin(ang) * 0.34, ang, -Math.cos(ang) * 0.34]
      );
    }

    group.add(cluster);
  });

  scene.add(group);

  // ---------------------------------------------------------------------------
  // 6. ANIMATION LOOP — update(t)
  // ---------------------------------------------------------------------------
  const tmpPos = new THREE.Vector3();
  const tmpTan = new THREE.Vector3();
  const tmpTanPrev = new THREE.Vector3();
  const tmpTanNext = new THREE.Vector3();

  function wrapAngle(a) {
    let r = (a + Math.PI) % (Math.PI * 2);
    if (r < 0) r += Math.PI * 2;
    return r - Math.PI;
  }

  function wrapUnit(u) {
    return ((u % 1) + 1) % 1;
  }

  function positionOnShelf(root, curve, u, maxBank, bankGain) {
    curve.getPointAt(u, tmpPos);
    curve.getTangentAt(u, tmpTan);

    const [cx, cz] = clampShelf(tmpPos.x, tmpPos.z);
    const cy = terrainHeight(cx, cz);
    root.position.set(cx, cy, cz);

    // Align local +Z heading with patrol tangent
    const heading = Math.atan2(tmpTan.x, tmpTan.z);
    root.rotation.y = heading;

    // Subtle terrain slope pitch so creatures climb snow ridges naturally
    const len = Math.hypot(tmpTan.x, tmpTan.z) || 1;
    const fx = tmpTan.x / len;
    const fz = tmpTan.z / len;
    const hFront = terrainHeight(cx + fx * 0.7, cz + fz * 0.7);
    const hBack = terrainHeight(cx - fx * 0.7, cz - fz * 0.7);
    const slope = Math.atan2(hFront - hBack, 1.4);
    root.rotation.x = Math.max(-0.28, Math.min(0.28, -slope * 0.65));

    // Smooth curvature-based banking into turns (averaged over two lookahead spans)
    const du1 = 0.015;
    const du2 = 0.032;
    curve.getTangentAt(wrapUnit(u - du1), tmpTanPrev);
    curve.getTangentAt(wrapUnit(u + du1), tmpTanNext);
    const rate1 = wrapAngle(
      Math.atan2(tmpTanNext.x, tmpTanNext.z) - Math.atan2(tmpTanPrev.x, tmpTanPrev.z)
    ) / (2 * du1);

    curve.getTangentAt(wrapUnit(u - du2), tmpTanPrev);
    curve.getTangentAt(wrapUnit(u + du2), tmpTanNext);
    const rate2 = wrapAngle(
      Math.atan2(tmpTanNext.x, tmpTanNext.z) - Math.atan2(tmpTanPrev.x, tmpTanPrev.z)
    ) / (2 * du2);

    const turnRate = rate1 * 0.55 + rate2 * 0.45;
    const bank = -Math.tanh(turnRate * bankGain) * maxBank;
    root.rotation.z = bank;
    return { turnRate, bank };
  }

  function update(t) {
    // 1. Patrol & animate Polar Bears (lumbering diagonal quadruped gait)
    for (let i = 0; i < polarBears.length; i++) {
      const b = polarBears[i];
      // Organic ponderous cadence modulation
      const w1 = 0.44 + i * 0.07;
      const w2 = 1.02 + i * 0.11;
      const p1 = b.phase * Math.PI * 2;
      const p2 = b.phase * Math.PI * 4 + 0.9;
      const a1 = 0.15;
      const a2 = 0.07;
      const speedMod = 1 + a1 * Math.cos(w1 * t + p1) + a2 * Math.cos(w2 * t + p2);
      const warpedT =
        t +
        (a1 / w1) * Math.sin(w1 * t + p1) +
        (a2 / w2) * Math.sin(w2 * t + p2);

      const u = wrapUnit(warpedT * b.speed + b.phase);
      const { turnRate, bank } = positionOnShelf(b.rig.root, b.curve, u, 0.12, 0.08);
      const turnLook = Math.tanh(turnRate * 0.08) * 0.2;

      const walk = warpedT * b.strideFreq + i * 2.1;
      const strideAmp = 0.92 + (speedMod - 1) * 0.4;
      const swingA = Math.sin(walk) * 0.44 * strideAmp;
      const swingB = Math.sin(walk + Math.PI) * 0.44 * strideAmp;

      b.rig.legs.fl.rotation.x = swingA;
      b.rig.legs.br.rotation.x = swingA * 0.92;
      b.rig.legs.fr.rotation.x = swingB;
      b.rig.legs.bl.rotation.x = swingB * 0.92;

      // Heavy lumbering shoulder roll, body pitch & lateral sway
      b.rig.body.position.y = 1.05 + Math.abs(Math.sin(walk)) * 0.08 * strideAmp;
      b.rig.body.rotation.x = Math.sin(walk * 2 - 0.5) * 0.035 + (speedMod - 1) * 0.05;
      b.rig.body.rotation.y = Math.sin(walk) * 0.045 + turnLook * 0.18;
      b.rig.body.rotation.z = Math.sin(walk) * 0.075;

      // Heavy head sway, gentle sniffing/breathing pitch & look-ahead into turns
      b.rig.headGroup.rotation.y = turnLook * 0.8 + Math.sin(walk * 0.5) * 0.15;
      b.rig.headGroup.rotation.x = 0.06 + Math.sin(walk * 2) * 0.04 + Math.sin(t * 0.85 + i * 1.9) * 0.045;
      b.rig.headGroup.rotation.z = -bank * 0.4 + Math.sin(walk * 0.5 + 0.7) * 0.055;
    }

    // 2. Patrol & animate Yetis (heavy stomping biped gait)
    for (let i = 0; i < yetis.length; i++) {
      const y = yetis[i];
      // Hulking rhythmic stride modulation
      const w1 = 0.5 + i * 0.08;
      const w2 = 1.16 + i * 0.12;
      const p1 = y.phase * Math.PI * 2 + 0.4;
      const p2 = y.phase * Math.PI * 3.5 + 1.3;
      const a1 = 0.16;
      const a2 = 0.08;
      const speedMod = 1 + a1 * Math.cos(w1 * t + p1) + a2 * Math.cos(w2 * t + p2);
      const warpedT =
        t +
        (a1 / w1) * Math.sin(w1 * t + p1) +
        (a2 / w2) * Math.sin(w2 * t + p2);

      const u = wrapUnit(warpedT * y.speed + y.phase);
      const { turnRate, bank } = positionOnShelf(y.rig.root, y.curve, u, 0.14, 0.08);
      const turnLook = Math.tanh(turnRate * 0.08) * 0.22;

      const step = warpedT * y.strideFreq + i * 1.7;
      const s = Math.sin(step);
      const strideAmp = 0.92 + (speedMod - 1) * 0.42;
      const stompLift = Math.pow(Math.abs(s), 0.75);

      // Opposite arm-leg swing with hulking forward reach
      y.rig.leftLeg.rotation.x = s * 0.52 * strideAmp;
      y.rig.rightLeg.rotation.x = -s * 0.52 * strideAmp;
      y.rig.leftArm.rotation.x = -s * 0.62 * strideAmp - 0.18;
      y.rig.rightArm.rotation.x = s * 0.62 * strideAmp - 0.18;
      y.rig.leftArm.rotation.z = 0.08 + Math.abs(s) * 0.08;
      y.rig.rightArm.rotation.z = -0.08 - Math.abs(s) * 0.08;

      // Heavy stomping bounce, hip shift, torso pitch & broad shoulder sway
      y.rig.pelvis.position.y = 1.38 + stompLift * 0.14 * strideAmp;
      y.rig.pelvis.rotation.z = s * 0.04;
      y.rig.torso.rotation.z = s * 0.11;
      y.rig.torso.rotation.y = -s * 0.12 + turnLook * 0.2;
      y.rig.torso.rotation.x = 0.14 + Math.abs(s) * 0.065 + (speedMod - 1) * 0.08;

      // Hulking head pitch, sway & look-ahead into turns
      y.rig.headGroup.rotation.y = turnLook * 0.75 + s * 0.14 + Math.sin(t * 0.9 + i * 2.2) * 0.08;
      y.rig.headGroup.rotation.x = -0.04 + Math.sin(step * 2 - 0.5) * 0.055 + Math.sin(t * 1.1 + i) * 0.04;
      y.rig.headGroup.rotation.z = -bank * 0.35 - s * 0.055;
    }

    // Subtle icy glint on Yeti eyes & crystalline spires
    matYetiEye.emissiveIntensity = 2.4 + Math.sin(t * 4.2) * 0.65;
    matIceSpire.emissiveIntensity = 0.36 + Math.sin(t * 1.8) * 0.14;

    // 3. Distress beacon pulse (sharp double-strobe SOS rhythm)
    for (let i = 0; i < beacons.length; i++) {
      const b = beacons[i];
      const cycle = ((t * 0.85 + b.phaseOffset) % 2.4 + 2.4) % 2.4;
      // Two bright flashes per cycle followed by a brief pause
      const flash1 = Math.exp(-Math.pow((cycle - 0.35) / 0.14, 2));
      const flash2 = Math.exp(-Math.pow((cycle - 0.85) / 0.14, 2));
      const pulse = Math.max(flash1, flash2);

      b.emitter.rotation.y = t * 1.8 + b.phaseOffset;
      b.emitterMat.emissiveIntensity = 1.4 + pulse * 3.8;

      const ringPhase = ((t * 0.9 + b.phaseOffset) % 1 + 1) % 1;
      const ringScale = 0.7 + ringPhase * 2.6;
      b.ring.scale.set(ringScale, ringScale, 1);
      b.ringMat.opacity = (1 - ringPhase) * (0.25 + pulse * 0.55);

      b.flareMat.opacity = 0.12 + pulse * 0.34;
      b.flareCone.scale.set(0.9 + pulse * 0.3, 1, 0.9 + pulse * 0.3);

      if (b.pointLight) {
        b.pointLight.intensity = 12 + pulse * 34;
      }
    }
  }

  // Run initial pose at t = 0 so creatures are grounded immediately on frame 1
  update(0);

  return { group, update };
}
