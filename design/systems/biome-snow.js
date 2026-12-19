// Map Agent 5: Snow / Whiteout Polish + Animated Polar Bears & Towering Yetis
// Zero imports. Exports buildSnowBiome(THREE, scene, terrainHeight) -> { group, update(t) }

export function buildSnowBiome(THREE, scene, terrainHeight) {
  const group = new THREE.Group();
  group.name = 'biome-snow-polish';

  const sampleY = typeof terrainHeight === 'function' ? terrainHeight : () => 0;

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

  // Scalar shelf clamps (zero allocations)
  function clampX(x) {
    return x < -20 ? -20 : x > 20 ? 20 : x;
  }
  function clampZ(z) {
    return z < -50 ? -50 : z > -26 ? -26 : z;
  }

  // ---------------------------------------------------------------------------
  // 1. POLAR BEARS (2x) — Broad-Shouldered Ivory Quadrupeds (shared geometries)
  // ---------------------------------------------------------------------------
  const bearGeos = {
    shoulderHump: new THREE.DodecahedronGeometry(0.76, 0),
    torso: new THREE.BoxGeometry(1.18, 0.92, 1.55),
    belly: new THREE.BoxGeometry(1.02, 0.36, 1.38),
    haunch: new THREE.DodecahedronGeometry(0.66, 0),
    tail: new THREE.BoxGeometry(0.24, 0.24, 0.28),
    neck: new THREE.BoxGeometry(0.74, 0.64, 0.55),
    skull: new THREE.BoxGeometry(0.68, 0.56, 0.72),
    snout: new THREE.BoxGeometry(0.42, 0.34, 0.52),
    jaw: new THREE.BoxGeometry(0.34, 0.16, 0.42),
    nose: new THREE.BoxGeometry(0.2, 0.14, 0.14),
    ear: new THREE.BoxGeometry(0.18, 0.18, 0.14),
    eye: new THREE.BoxGeometry(0.08, 0.09, 0.08),
    upperLegFront: new THREE.BoxGeometry(0.44, 0.52, 0.46),
    upperLegBack: new THREE.BoxGeometry(0.46, 0.52, 0.52),
    lowerLeg: new THREE.BoxGeometry(0.36, 0.44, 0.38),
    paw: new THREE.BoxGeometry(0.42, 0.2, 0.52),
    claw: new THREE.BoxGeometry(0.07, 0.09, 0.14)
  };

  function createPolarBear(scaleFactor) {
    const root = new THREE.Group();
    root.rotation.order = 'YXZ';
    const body = new THREE.Group();
    body.position.y = 1.05;
    root.add(body);

    addPart(body, bearGeos.shoulderHump, matPolarFur, [0, 0.22, 0.52], [0.1, 0, 0], [1.08, 0.96, 1.0]);
    addPart(body, bearGeos.torso, matPolarFur, [0, 0.08, -0.05]);
    addPart(body, bearGeos.belly, matPolarShade, [0, -0.26, -0.05]);
    addPart(body, bearGeos.haunch, matPolarFur, [0, 0.1, -0.78], [0, 0.2, 0], [1.02, 0.92, 0.96]);
    addPart(body, bearGeos.tail, matPolarShade, [0, 0.22, -1.32], [-0.35, 0, 0]);

    const headGroup = new THREE.Group();
    headGroup.position.set(0, 0.32, 0.98);
    body.add(headGroup);

    addPart(headGroup, bearGeos.neck, matPolarFur, [0, -0.06, 0.06], [0.18, 0, 0]);
    addPart(headGroup, bearGeos.skull, matPolarFur, [0, 0.04, 0.44]);
    addPart(headGroup, bearGeos.snout, matPolarSnout, [0, -0.07, 0.88]);
    addPart(headGroup, bearGeos.jaw, matPolarShade, [0, -0.24, 0.82]);
    addPart(headGroup, bearGeos.nose, matDarkFeature, [0, 0.0, 1.14]);
    addPart(headGroup, bearGeos.ear, matPolarShade, [-0.26, 0.34, 0.32], [0, 0, 0.2]);
    addPart(headGroup, bearGeos.ear, matPolarShade, [0.26, 0.34, 0.32], [0, 0, -0.2]);
    addPart(headGroup, bearGeos.eye, matDarkFeature, [-0.28, 0.11, 0.74]);
    addPart(headGroup, bearGeos.eye, matDarkFeature, [0.28, 0.11, 0.74]);

    function makeBearLeg(x, z, isFront) {
      const pivot = new THREE.Group();
      pivot.position.set(x, 0.92, z);
      root.add(pivot);

      addPart(pivot, isFront ? bearGeos.upperLegFront : bearGeos.upperLegBack, matPolarFur, [0, -0.22, 0]);
      addPart(pivot, bearGeos.lowerLeg, matPolarShade, [0, -0.62, 0.03]);
      addPart(pivot, bearGeos.paw, matPolarSnout, [0, -0.82, 0.1]);
      for (let c = -1; c <= 1; c++) {
        addPart(pivot, bearGeos.claw, matDarkFeature, [c * 0.12, -0.86, 0.36]);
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
  // 2. TOWERING YETIS (2x) — Hulking Frost Titans with Articulated Elbows,
  //    Knees, Roaring Jaw, Shoulder-Roll & Chest-Thump Locomotion
  // ---------------------------------------------------------------------------
  const yetiGeos = {
    pelvis: new THREE.BoxGeometry(1.24, 0.56, 0.88),
    chest: new THREE.BoxGeometry(1.94, 1.32, 1.18),
    pectoral: new THREE.BoxGeometry(1.56, 0.68, 0.3),
    shoulderMantle: new THREE.DodecahedronGeometry(0.94, 0),
    maneHump: new THREE.DodecahedronGeometry(0.84, 0),
    sideSpire: new THREE.ConeGeometry(0.24, 0.94, 5),
    centerSpire: new THREE.ConeGeometry(0.3, 1.24, 5),
    shoulderSpire: new THREE.ConeGeometry(0.18, 0.62, 5),
    crown: new THREE.DodecahedronGeometry(0.6, 0),
    face: new THREE.BoxGeometry(0.76, 0.58, 0.48),
    brow: new THREE.BoxGeometry(0.88, 0.22, 0.36),
    jaw: new THREE.BoxGeometry(0.6, 0.26, 0.4),
    fang: new THREE.ConeGeometry(0.068, 0.22, 4),
    eye: new THREE.BoxGeometry(0.18, 0.11, 0.1),
    upperArm: new THREE.BoxGeometry(0.62, 0.96, 0.64),
    forearm: new THREE.BoxGeometry(0.7, 1.02, 0.72),
    fist: new THREE.BoxGeometry(0.76, 0.56, 0.78),
    knuckleClaw: new THREE.ConeGeometry(0.08, 0.26, 4),
    thigh: new THREE.BoxGeometry(0.58, 0.74, 0.62),
    shin: new THREE.BoxGeometry(0.52, 0.64, 0.56),
    foot: new THREE.BoxGeometry(0.64, 0.28, 0.88)
  };

  function createYeti(scaleFactor) {
    const root = new THREE.Group();
    root.rotation.order = 'YXZ';

    // Pelvis / Waist anchor
    const pelvis = new THREE.Group();
    pelvis.position.y = 1.46;
    root.add(pelvis);

    addPart(pelvis, yetiGeos.pelvis, matYetiBlueFur, [0, 0, 0]);

    // Hulking Upper Torso (rolls & twists broadly over pelvis)
    const torso = new THREE.Group();
    torso.position.set(0, 0.34, 0.06);
    pelvis.add(torso);

    // Massive broad barrel chest & sculpted pectoral plate for chest-thump silhouette
    addPart(torso, yetiGeos.chest, matYetiFur, [0, 0.72, 0.06]);
    addPart(torso, yetiGeos.pectoral, matYetiBlueFur, [0, 0.82, 0.56]);

    // Hunched pale-blue shoulder mantles + glacial ice shoulder horns
    addPart(torso, yetiGeos.shoulderMantle, matYetiBlueFur, [-0.72, 1.2, -0.02], [0.2, 0.3, 0.25], [0.96, 0.82, 0.88]);
    addPart(torso, yetiGeos.shoulderMantle, matYetiBlueFur, [0.72, 1.2, -0.02], [0.2, -0.3, -0.25], [0.96, 0.82, 0.88]);
    addPart(torso, yetiGeos.shoulderSpire, matIceSpire, [-1.1, 1.62, -0.06], [-0.15, 0, 0.52]);
    addPart(torso, yetiGeos.shoulderSpire, matIceSpire, [1.1, 1.62, -0.06], [-0.15, 0, -0.52]);

    // Center fur mane hump & towering glacial back-ridge ice shards
    addPart(torso, yetiGeos.maneHump, matYetiFur, [0, 1.38, -0.14], [0, 0, 0], [1.22, 0.88, 0.92]);
    addPart(torso, yetiGeos.sideSpire, matIceSpire, [-0.48, 1.72, -0.38], [-0.42, 0.2, 0.28]);
    addPart(torso, yetiGeos.centerSpire, matIceSpire, [0, 1.88, -0.46], [-0.48, 0, 0]);
    addPart(torso, yetiGeos.sideSpire, matIceSpire, [0.48, 1.72, -0.38], [-0.42, -0.2, -0.28]);

    // Head Group with hinged snarling jaw
    const headGroup = new THREE.Group();
    headGroup.position.set(0, 1.46, 0.44);
    torso.add(headGroup);

    addPart(headGroup, yetiGeos.crown, matYetiFur, [0, 0.24, -0.04], [0, 0.4, 0], [1.08, 0.95, 1.04]);
    addPart(headGroup, yetiGeos.face, matYetiSkin, [0, 0.04, 0.22]);
    addPart(headGroup, yetiGeos.brow, matYetiBlueFur, [0, 0.28, 0.38], [0.16, 0, 0]);
    addPart(headGroup, yetiGeos.eye, matYetiEye, [-0.2, 0.13, 0.46]);
    addPart(headGroup, yetiGeos.eye, matYetiEye, [0.2, 0.13, 0.46]);

    // Articulated roaring lower jaw + fangs
    const jawPivot = new THREE.Group();
    jawPivot.position.set(0, -0.18, 0.18);
    headGroup.add(jawPivot);

    addPart(jawPivot, yetiGeos.jaw, matYetiSkin, [0, -0.08, 0.14]);
    addPart(jawPivot, yetiGeos.fang, matYetiFang, [-0.17, 0.06, 0.3], [0, 0, 0]);
    addPart(jawPivot, yetiGeos.fang, matYetiFang, [0.17, 0.06, 0.3], [0, 0, 0]);

    // Massive Articulated Gorilla-Reach Arms (Shoulder -> Elbow -> Frosted Fist)
    function makeYetiArm(side) {
      const shoulder = new THREE.Group();
      shoulder.position.set(side * 1.24, 1.14, 0.08);
      torso.add(shoulder);

      addPart(shoulder, yetiGeos.upperArm, matYetiFur, [side * 0.08, -0.44, 0], [0, 0, side * -0.08]);

      const elbow = new THREE.Group();
      elbow.position.set(side * 0.12, -0.9, 0.04);
      shoulder.add(elbow);

      addPart(elbow, yetiGeos.forearm, matYetiBlueFur, [0, -0.46, 0.06], [-0.12, 0, 0]);
      addPart(elbow, yetiGeos.fist, matYetiSkin, [0, -1.0, 0.14]);
      for (let c = -1; c <= 1; c++) {
        addPart(elbow, yetiGeos.knuckleClaw, matIceSpire, [c * 0.2, -1.24, 0.34], [Math.PI * 0.85, 0, 0]);
      }

      return { shoulder, elbow };
    }

    const leftArmRig = makeYetiArm(-1);
    const rightArmRig = makeYetiArm(1);

    // Sturdy Articulated Stomping Legs (Hip -> Knee -> Snow-Stomping Foot)
    function makeYetiLeg(side) {
      const hip = new THREE.Group();
      hip.position.set(side * 0.48, 1.42, 0);
      root.add(hip);

      addPart(hip, yetiGeos.thigh, matYetiFur, [0, -0.34, 0]);

      const knee = new THREE.Group();
      knee.position.set(0, -0.68, 0);
      hip.add(knee);

      addPart(knee, yetiGeos.shin, matYetiBlueFur, [0, -0.28, -0.02]);
      addPart(knee, yetiGeos.foot, matYetiSkin, [0, -0.58, 0.16]);

      return { hip, knee };
    }

    const leftLegRig = makeYetiLeg(-1);
    const rightLegRig = makeYetiLeg(1);

    root.scale.setScalar(scaleFactor);
    return {
      root,
      pelvis,
      torso,
      headGroup,
      jawPivot,
      leftArm: leftArmRig.shoulder,
      leftElbow: leftArmRig.elbow,
      rightArm: rightArmRig.shoulder,
      rightElbow: rightArmRig.elbow,
      leftLeg: leftLegRig.hip,
      leftKnee: leftLegRig.knee,
      rightLeg: rightLegRig.hip,
      rightKnee: rightLegRig.knee
    };
  }

  // ---------------------------------------------------------------------------
  // 3. CREATURE PATROL ROUTES (strictly inside x: -20..20, z: -26..-50)
  // ---------------------------------------------------------------------------
  function buildPatrolCurve(pointsXZ) {
    const pts = pointsXZ.map(([x, z]) => new THREE.Vector3(clampX(x), 0, clampZ(z)));
    return new THREE.CatmullRomCurve3(pts, true, 'centripetal');
  }

  const polarBears = [
    {
      rig: createPolarBear(1.14),
      curve: buildPatrolCurve([
        [-17, -30], [-14, -36], [-18, -42], [-12, -45], [-8, -40], [-9, -35], [-15, -28]
      ]),
      speed: 0.028,
      phase: 0.08,
      strideFreq: 4.8
    },
    {
      rig: createPolarBear(1.06),
      curve: buildPatrolCurve([
        [10, -28], [16, -30], [18, -36], [15, -40], [10, -37], [11, -31]
      ]),
      speed: 0.032,
      phase: 0.55,
      strideFreq: 5.1
    }
  ];

  polarBears.forEach((b) => group.add(b.rig.root));

  // Towering Yetis patrol near the Arctic Radome (-5.5, -38.5) & Crevasses (0, -46.5) / (10, -47)
  // Boosted silhouette scale (1.36 / 1.48) so Yetis stand unmistakably tall above the snow drifts!
  const yetis = [
    {
      rig: createYeti(1.36),
      curve: buildPatrolCurve([
        [-9, -41], [-5, -46], [2, -48], [4, -41], [0, -35], [-6, -33]
      ]),
      speed: 0.023,
      phase: 0.15,
      strideFreq: 3.4
    },
    {
      rig: createYeti(1.48),
      curve: buildPatrolCurve([
        [5, -42], [9, -48], [15, -46], [14, -40], [9, -39], [6, -40]
      ]),
      speed: 0.021,
      phase: 0.62,
      strideFreq: 3.1
    }
  ];

  yetis.forEach((y) => group.add(y.rig.root));

  // ---------------------------------------------------------------------------
  // 4. GLOWING CYAN DISTRESS BEACON FLARES AT THE ARCTIC STATION (shared geos)
  // ---------------------------------------------------------------------------
  const beacons = [];

  const beaconGeos = {
    tripodBase: new THREE.CylinderGeometry(0.42, 0.62, 0.45, 6),
    tripodStrut: new THREE.BoxGeometry(0.14, 0.72, 0.14),
    mastUnit: new THREE.CylinderGeometry(0.08, 0.14, 1.0, 6),
    crossbarX: new THREE.BoxGeometry(0.85, 0.08, 0.14),
    crossbarZ: new THREE.BoxGeometry(0.14, 0.08, 0.85),
    emitter: new THREE.OctahedronGeometry(0.32, 0),
    ring: new THREE.RingGeometry(0.36, 0.52, 16),
    flareConeUnit: new THREE.CylinderGeometry(0.65, 0.14, 1.0, 8, 1, true),
    groundCanister: new THREE.CylinderGeometry(0.14, 0.18, 0.52, 6),
    groundEmitter: new THREE.OctahedronGeometry(0.18, 0),
    groundRing: new THREE.RingGeometry(0.22, 0.34, 12),
    groundFlare: new THREE.CylinderGeometry(0.38, 0.08, 2.6, 7, 1, true)
  };

  function createDistressBeacon(x, z, mastHeight, hasPointLight, phaseOffset) {
    const bx = clampX(x);
    const bz = clampZ(z);
    const by = sampleY(bx, bz);
    const beaconGroup = new THREE.Group();
    beaconGroup.position.set(bx, by, bz);

    addPart(beaconGroup, beaconGeos.tripodBase, matBeaconMetal, [0, 0.15, 0]);
    for (let i = 0; i < 3; i++) {
      const a = (i / 3) * Math.PI * 2;
      addPart(
        beaconGroup,
        beaconGeos.tripodStrut,
        matBeaconTrim,
        [Math.cos(a) * 0.42, 0.32, Math.sin(a) * 0.42],
        [Math.sin(a) * 0.32, 0, -Math.cos(a) * 0.32]
      );
    }

    addPart(beaconGroup, beaconGeos.mastUnit, matBeaconMetal, [0, mastHeight * 0.5 + 0.2, 0], null, [1, mastHeight, 1]);
    addPart(beaconGroup, beaconGeos.crossbarX, matBeaconTrim, [0, mastHeight * 0.72, 0]);
    addPart(beaconGroup, beaconGeos.crossbarZ, matBeaconTrim, [0, mastHeight * 0.72, 0]);

    const emitterMat = new THREE.MeshStandardMaterial({
      color: '#a5f3fc',
      emissive: '#06b6d4',
      emissiveIntensity: 3.2,
      roughness: 0.15,
      flatShading: true
    });
    const emitterY = mastHeight + 0.32;
    const emitter = new THREE.Mesh(beaconGeos.emitter, emitterMat);
    emitter.position.set(0, emitterY, 0);
    beaconGroup.add(emitter);

    const ringMat = new THREE.MeshBasicMaterial({
      color: '#38bdf8',
      transparent: true,
      opacity: 0.65,
      side: THREE.DoubleSide,
      depthWrite: false
    });
    const ring = new THREE.Mesh(beaconGeos.ring, ringMat);
    ring.rotation.x = -Math.PI / 2;
    ring.position.set(0, emitterY, 0);
    beaconGroup.add(ring);

    const flareMat = new THREE.MeshBasicMaterial({
      color: '#22d3ee',
      transparent: true,
      opacity: 0.24,
      side: THREE.DoubleSide,
      depthWrite: false
    });
    const flareH = mastHeight * 1.45 + 2.2;
    const flareCone = new THREE.Mesh(beaconGeos.flareConeUnit, flareMat);
    flareCone.scale.set(1, flareH, 1);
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
      flareH,
      pointLight,
      phaseOffset
    });
  }

  createDistressBeacon(-1.2, -35.4, 4.4, true, 0.0);
  createDistressBeacon(8.5, -32.2, 3.1, false, 1.9);
  createDistressBeacon(-13.4, -30.6, 2.9, false, 3.7);

  const groundFlares = [
    [-6.6, -34.4, 0.8],
    [2.4, -35.8, 2.6]
  ];
  groundFlares.forEach(([fx, fz, ph]) => {
    const cx = clampX(fx);
    const cz = clampZ(fz);
    const fy = sampleY(cx, cz);
    const fGroup = new THREE.Group();
    fGroup.position.set(cx, fy, cz);

    addPart(fGroup, beaconGeos.groundCanister, matBeaconMetal, [0, 0.22, 0], [0.12, 0, -0.08]);

    const emitterMat = new THREE.MeshStandardMaterial({
      color: '#cffafe',
      emissive: '#22d3ee',
      emissiveIntensity: 3.0,
      roughness: 0.2,
      flatShading: true
    });
    const emitter = new THREE.Mesh(beaconGeos.groundEmitter, emitterMat);
    emitter.position.set(0.02, 0.54, 0.02);
    fGroup.add(emitter);

    const ringMat = new THREE.MeshBasicMaterial({
      color: '#67e8f9',
      transparent: true,
      opacity: 0.5,
      side: THREE.DoubleSide,
      depthWrite: false
    });
    const ring = new THREE.Mesh(beaconGeos.groundRing, ringMat);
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
    const flareCone = new THREE.Mesh(beaconGeos.groundFlare, flareMat);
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
      flareH: 1,
      pointLight: null,
      phaseOffset: ph
    });
  });

  // ---------------------------------------------------------------------------
  // 5. CRYSTALLINE ICE SPIRES (3 shared unit geometries across all 11 clusters)
  // ---------------------------------------------------------------------------
  const iceCollarGeo = new THREE.DodecahedronGeometry(0.95, 0);
  const icePrimarySpireGeo = new THREE.ConeGeometry(0.58, 1.0, 5);
  const iceShardGeo = new THREE.ConeGeometry(0.32, 1.0, 5);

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
    const cx = clampX(sx);
    const cz = clampZ(sz);
    const sy = sampleY(cx, cz);
    const cluster = new THREE.Group();
    cluster.position.set(cx, sy - 0.22, cz);
    cluster.rotation.y = yaw;

    addPart(cluster, iceCollarGeo, matIceBase, [0, 0.12, 0], [0, idx * 0.7, 0], [1.25, 0.42, 1.15]);

    addPart(
      cluster,
      icePrimarySpireGeo,
      matIceSpire,
      [0, h * 0.5, 0],
      [(idx % 2 === 0 ? 1 : -1) * 0.08, idx * 0.5, 0.06],
      [1, h, 1]
    );

    const shardCount = 2 + (idx % 2);
    for (let s = 0; s < shardCount; s++) {
      const ang = (s / shardCount) * Math.PI * 2 + 0.5;
      const sh = h * (0.48 + (s % 2) * 0.16);
      const dist = 0.52 + s * 0.08;
      addPart(
        cluster,
        iceShardGeo,
        matIceSpire,
        [Math.cos(ang) * dist, sh * 0.44, Math.sin(ang) * dist],
        [Math.sin(ang) * 0.34, ang, -Math.cos(ang) * 0.34],
        [1, sh, 1]
      );
    }

    group.add(cluster);
  });

  scene.add(group);

  // ---------------------------------------------------------------------------
  // 6. ZERO-ALLOCATION ANIMATION LOOP — update(t)
  // ---------------------------------------------------------------------------
  // Hoisted scratch vectors & output slots — zero per-frame allocations
  const tmpPos = new THREE.Vector3();
  const tmpTan = new THREE.Vector3();
  const tmpTanPrev = new THREE.Vector3();
  const tmpTanNext = new THREE.Vector3();
  const tmpTanPtA = new THREE.Vector3();
  const tmpTanPtB = new THREE.Vector3();
  const _shelfOut = { turnRate: 0, bank: 0 };

  function wrapAngle(a) {
    let r = (a + Math.PI) % (Math.PI * 2);
    if (r < 0) r += Math.PI * 2;
    return r - Math.PI;
  }

  function wrapUnit(u) {
    return ((u % 1) + 1) % 1;
  }

  function smoothstep(edge0, edge1, x) {
    const u = x <= edge0 ? 0 : x >= edge1 ? 1 : (x - edge0) / (edge1 - edge0);
    return u * u * (3 - 2 * u);
  }

  function lerp(a, b, alpha) {
    return a + (b - a) * alpha;
  }

  // Zero-allocation tangent sampler (avoids Curve.getTangent's internal Vector3 allocations)
  function sampleCurveTangentAt(curve, u, out) {
    const d = 0.002;
    curve.getPointAt(wrapUnit(u - d), tmpTanPtA);
    curve.getPointAt(wrapUnit(u + d), tmpTanPtB);
    out.subVectors(tmpTanPtB, tmpTanPtA);
    const len = out.length();
    if (len > 1e-6) out.divideScalar(len);
    return out;
  }

  function positionOnShelf(root, curve, u, maxBank, bankGain) {
    curve.getPointAt(u, tmpPos);
    sampleCurveTangentAt(curve, u, tmpTan);

    const cx = clampX(tmpPos.x);
    const cz = clampZ(tmpPos.z);
    const cy = sampleY(cx, cz);
    root.position.set(cx, cy, cz);

    const heading = Math.atan2(tmpTan.x, tmpTan.z);
    root.rotation.y = heading;

    const len = Math.hypot(tmpTan.x, tmpTan.z) || 1;
    const fx = tmpTan.x / len;
    const fz = tmpTan.z / len;
    const hFront = sampleY(cx + fx * 0.7, cz + fz * 0.7);
    const hBack = sampleY(cx - fx * 0.7, cz - fz * 0.7);
    const slope = Math.atan2(hFront - hBack, 1.4);
    root.rotation.x = Math.max(-0.28, Math.min(0.28, -slope * 0.65));

    const du1 = 0.015;
    const du2 = 0.032;
    sampleCurveTangentAt(curve, u - du1, tmpTanPrev);
    sampleCurveTangentAt(curve, u + du1, tmpTanNext);
    const rate1 = wrapAngle(
      Math.atan2(tmpTanNext.x, tmpTanNext.z) - Math.atan2(tmpTanPrev.x, tmpTanPrev.z)
    ) / (2 * du1);

    sampleCurveTangentAt(curve, u - du2, tmpTanPrev);
    sampleCurveTangentAt(curve, u + du2, tmpTanNext);
    const rate2 = wrapAngle(
      Math.atan2(tmpTanNext.x, tmpTanNext.z) - Math.atan2(tmpTanPrev.x, tmpTanPrev.z)
    ) / (2 * du2);

    const turnRate = rate1 * 0.55 + rate2 * 0.45;
    const bank = -Math.tanh(turnRate * bankGain) * maxBank;
    root.rotation.z = bank;
    _shelfOut.turnRate = turnRate;
    _shelfOut.bank = bank;
    return _shelfOut;
  }

  function update(t) {
    const time = typeof t === 'number' ? t : 0;

    // 1. Patrol & animate Polar Bears (lumbering diagonal quadruped gait)
    for (let i = 0; i < polarBears.length; i++) {
      const b = polarBears[i];
      const w1 = 0.44 + i * 0.07;
      const w2 = 1.02 + i * 0.11;
      const p1 = b.phase * Math.PI * 2;
      const p2 = b.phase * Math.PI * 4 + 0.9;
      const a1 = 0.15;
      const a2 = 0.07;
      const speedMod = 1 + a1 * Math.cos(w1 * time + p1) + a2 * Math.cos(w2 * time + p2);
      const warpedT =
        time +
        (a1 / w1) * Math.sin(w1 * time + p1) +
        (a2 / w2) * Math.sin(w2 * time + p2);

      const u = wrapUnit(warpedT * b.speed + b.phase);
      positionOnShelf(b.rig.root, b.curve, u, 0.12, 0.08);
      const turnRate = _shelfOut.turnRate;
      const bank = _shelfOut.bank;
      const turnLook = Math.tanh(turnRate * 0.08) * 0.2;

      const walk = warpedT * b.strideFreq + i * 2.1;
      const strideAmp = 0.92 + (speedMod - 1) * 0.4;
      const swingA = Math.sin(walk) * 0.44 * strideAmp;
      const swingB = Math.sin(walk + Math.PI) * 0.44 * strideAmp;

      b.rig.legs.fl.rotation.x = swingA;
      b.rig.legs.br.rotation.x = swingA * 0.92;
      b.rig.legs.fr.rotation.x = swingB;
      b.rig.legs.bl.rotation.x = swingB * 0.92;

      b.rig.body.position.y = 1.05 + Math.abs(Math.sin(walk)) * 0.08 * strideAmp;
      b.rig.body.rotation.x = Math.sin(walk * 2 - 0.5) * 0.035 + (speedMod - 1) * 0.05;
      b.rig.body.rotation.y = Math.sin(walk) * 0.045 + turnLook * 0.18;
      b.rig.body.rotation.z = Math.sin(walk) * 0.075;

      b.rig.headGroup.rotation.y = turnLook * 0.8 + Math.sin(walk * 0.5) * 0.15;
      b.rig.headGroup.rotation.x = 0.06 + Math.sin(walk * 2) * 0.04 + Math.sin(time * 0.85 + i * 1.9) * 0.045;
      b.rig.headGroup.rotation.z = -bank * 0.4 + Math.sin(walk * 0.5 + 0.7) * 0.055;
    }

    // 2. Patrol & animate Towering Yetis (fluid arm-swing, shoulder-roll & chest-thump!)
    let peakThump = 0;
    for (let i = 0; i < yetis.length; i++) {
      const y = yetis[i];
      const rig = y.rig;

      const w1 = 0.48 + i * 0.08;
      const w2 = 1.12 + i * 0.12;
      const p1 = y.phase * Math.PI * 2 + 0.4;
      const p2 = y.phase * Math.PI * 3.5 + 1.3;
      const a1 = 0.16;
      const a2 = 0.08;
      const speedMod = 1 + a1 * Math.cos(w1 * time + p1) + a2 * Math.cos(w2 * time + p2);
      const warpedT =
        time +
        (a1 / w1) * Math.sin(w1 * time + p1) +
        (a2 / w2) * Math.sin(w2 * time + p2);

      // Periodic smooth chest-thump window (~26% of every ~6.2s cycle, staggered between Yetis)
      const thumpCycle = ((time * 0.16 + i * 0.48) % 1 + 1) % 1;
      const thumpIn = smoothstep(0.68, 0.75, thumpCycle);
      const thumpOut = 1 - smoothstep(0.92, 0.99, thumpCycle);
      const thumpBlend = thumpIn * thumpOut;
      if (thumpBlend > peakThump) peakThump = thumpBlend;

      const u = wrapUnit(warpedT * y.speed + y.phase);
      positionOnShelf(rig.root, y.curve, u, 0.15, 0.08);
      const turnRate = _shelfOut.turnRate;
      const bank = _shelfOut.bank;
      const turnLook = Math.tanh(turnRate * 0.08) * 0.24;

      const step = warpedT * y.strideFreq + i * 1.7;
      const s = Math.sin(step);
      const c = Math.cos(step);
      const strideAmp = (0.94 + (speedMod - 1) * 0.42) * (1 - thumpBlend * 0.42);
      const stompLift = Math.pow(Math.abs(s), 0.72);

      // Articulated heavy stomping legs with swinging knee flexion
      rig.leftLeg.rotation.x = s * 0.56 * strideAmp;
      rig.rightLeg.rotation.x = -s * 0.56 * strideAmp;
      rig.leftKnee.rotation.x = Math.max(0, -c) * 0.62 * strideAmp + 0.06;
      rig.rightKnee.rotation.x = Math.max(0, c) * 0.62 * strideAmp + 0.06;

      // Normal gorilla-swagger arm swing with phase-lagged elbow follow-through
      const walkLeftArmX = -s * 0.76 * strideAmp - 0.16;
      const walkRightArmX = s * 0.76 * strideAmp - 0.16;
      const walkLeftArmZ = -0.14 - Math.abs(s) * 0.12;
      const walkRightArmZ = 0.14 + Math.abs(s) * 0.12;
      const walkLeftElbowX = -0.34 - Math.max(0, s) * 0.48 * strideAmp;
      const walkRightElbowX = -0.34 - Math.max(0, -s) * 0.48 * strideAmp;

      // Chest-thump beat cadence: rapid alternating left-right fist strikes against barrel chest
      const beatWave = Math.sin(time * 15.2 + i * 2.1);
      const leftStrike = 0.5 + 0.5 * beatWave;
      const rightStrike = 0.5 - 0.5 * beatWave;
      const impactPulse = Math.abs(beatWave) * thumpBlend;

      const thumpLeftArmX = -0.78 - leftStrike * 0.16;
      const thumpRightArmX = -0.78 - rightStrike * 0.16;
      const thumpLeftArmZ = -0.36 + leftStrike * 0.24;
      const thumpRightArmZ = 0.36 - rightStrike * 0.24;
      const thumpLeftElbowX = -0.88 - leftStrike * 0.34;
      const thumpRightElbowX = -0.88 - rightStrike * 0.34;
      const thumpLeftElbowZ = 0.58 + leftStrike * 0.66;
      const thumpRightElbowZ = -0.58 - rightStrike * 0.66;

      // Smoothly blend patrol arm-swing <-> chest-thump pose
      rig.leftArm.rotation.x = lerp(walkLeftArmX, thumpLeftArmX, thumpBlend);
      rig.rightArm.rotation.x = lerp(walkRightArmX, thumpRightArmX, thumpBlend);
      rig.leftArm.rotation.z = lerp(walkLeftArmZ, thumpLeftArmZ, thumpBlend);
      rig.rightArm.rotation.z = lerp(walkRightArmZ, thumpRightArmZ, thumpBlend);

      rig.leftElbow.rotation.x = lerp(walkLeftElbowX, thumpLeftElbowX, thumpBlend);
      rig.rightElbow.rotation.x = lerp(walkRightElbowX, thumpRightElbowX, thumpBlend);
      rig.leftElbow.rotation.z = lerp(0.08, thumpLeftElbowZ, thumpBlend);
      rig.rightElbow.rotation.z = lerp(-0.08, thumpRightElbowZ, thumpBlend);

      // Pronounced shoulder-roll, lateral hip waddle, heavy stomp bounce & chest-thump rear-back
      rig.pelvis.position.y = 1.46 + stompLift * 0.18 * strideAmp + impactPulse * 0.04;
      rig.pelvis.position.x = s * 0.1 * strideAmp;
      rig.pelvis.rotation.z = s * 0.06 * strideAmp;

      const walkTorsoX = 0.16 + Math.abs(s) * 0.08 + (speedMod - 1) * 0.08;
      const thumpTorsoX = -0.22 + impactPulse * 0.08;
      rig.torso.rotation.x = lerp(walkTorsoX, thumpTorsoX, thumpBlend);
      rig.torso.rotation.z = s * 0.16 * (1 - thumpBlend * 0.5) + beatWave * 0.07 * thumpBlend;
      rig.torso.rotation.y = -s * 0.18 * (1 - thumpBlend * 0.5) + beatWave * 0.1 * thumpBlend + turnLook * 0.22;

      // Hulking head counter-roll, turn scanning & skyward roar during chest-thump
      rig.headGroup.rotation.y = turnLook * 0.78 + s * 0.14 * (1 - thumpBlend) + Math.sin(time * 0.9 + i * 2.2) * 0.08;
      rig.headGroup.rotation.x = lerp(
        -0.04 + Math.sin(step * 2 - 0.5) * 0.06 + Math.sin(time * 1.1 + i) * 0.04,
        -0.34 - impactPulse * 0.06,
        thumpBlend
      );
      rig.headGroup.rotation.z = -bank * 0.35 - s * 0.07 * (1 - thumpBlend);
      rig.jawPivot.rotation.x = 0.04 + thumpBlend * (0.38 + impactPulse * 0.12) + Math.max(0, Math.sin(time * 2.2 + i * 1.9)) * 0.08;
    }

    // Subtle icy glint on Yeti eyes (flares brighter during chest-thump roar) & crystalline spires
    matYetiEye.emissiveIntensity = 2.4 + Math.sin(time * 4.2) * 0.65 + peakThump * 1.6;
    matIceSpire.emissiveIntensity = 0.36 + Math.sin(time * 1.8) * 0.14;

    // 3. Distress beacon pulse (sharp double-strobe SOS rhythm)
    for (let i = 0; i < beacons.length; i++) {
      const b = beacons[i];
      const cycle = ((time * 0.85 + b.phaseOffset) % 2.4 + 2.4) % 2.4;
      const flash1 = Math.exp(-Math.pow((cycle - 0.35) / 0.14, 2));
      const flash2 = Math.exp(-Math.pow((cycle - 0.85) / 0.14, 2));
      const pulse = Math.max(flash1, flash2);

      b.emitter.rotation.y = time * 1.8 + b.phaseOffset;
      b.emitterMat.emissiveIntensity = 1.4 + pulse * 3.8;

      const ringPhase = ((time * 0.9 + b.phaseOffset) % 1 + 1) % 1;
      const ringScale = 0.7 + ringPhase * 2.6;
      b.ring.scale.set(ringScale, ringScale, 1);
      b.ringMat.opacity = (1 - ringPhase) * (0.25 + pulse * 0.55);

      b.flareMat.opacity = 0.12 + pulse * 0.34;
      const fRad = 0.9 + pulse * 0.3;
      b.flareCone.scale.set(fRad, b.flareH, fRad);

      if (b.pointLight) {
        b.pointLight.intensity = 12 + pulse * 34;
      }
    }
  }

  // Run initial pose at t = 0 so creatures are grounded immediately on frame 1
  update(0);

  return { group, update };
}
