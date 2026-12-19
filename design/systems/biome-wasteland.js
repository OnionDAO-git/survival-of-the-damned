// Radioactive Wasteland Biome System (East: x 26..50, z -14..14)
// Procedural Shambling Zombies (9x around Crater, Office Ruin & Bunker),
// Glowing Ghouls, Bubbling Toxic Barrels, Rising Radiation Vapor Puffs,
// and Bunker Hazard Beacon.
// Zero imports — receives THREE, scene, and terrainHeight(x, z).

export function buildWastelandBiome(THREE, scene, terrainHeight) {
  const group = new THREE.Group();
  group.name = 'biome-wasteland';

  const getY = (x, z) => (typeof terrainHeight === 'function' ? terrainHeight(x, z) : 0);

  // Shared materials
  const matDarkSteel = new THREE.MeshStandardMaterial({
    color: 0x30363d,
    roughness: 0.78,
    metalness: 0.45,
    flatShading: true
  });
  const matRustedBarrel = new THREE.MeshStandardMaterial({
    color: 0x4b5340,
    roughness: 0.85,
    metalness: 0.35,
    flatShading: true
  });
  const matHazardYellow = new THREE.MeshStandardMaterial({
    color: 0xeab308,
    roughness: 0.55,
    metalness: 0.2,
    flatShading: true
  });
  const matHazardBlack = new THREE.MeshStandardMaterial({
    color: 0x18181b,
    roughness: 0.8,
    metalness: 0.25,
    flatShading: true
  });
  const matSludge = new THREE.MeshStandardMaterial({
    color: 0x84cc16,
    emissive: 0x4ade80,
    emissiveIntensity: 1.4,
    roughness: 0.25,
    metalness: 0.1,
    flatShading: true
  });
  const matBubble = new THREE.MeshStandardMaterial({
    color: 0xbef264,
    emissive: 0x65a30d,
    emissiveIntensity: 1.6,
    roughness: 0.15,
    transparent: true,
    opacity: 0.85,
    flatShading: true
  });

  // =========================================================================
  // 1. PROCEDURAL ZOMBIES (9 hunched shamblers with shared mats & geometries)
  // =========================================================================
  const zombieSkinMats = [0x6e7f68, 0x5f705c, 0x76856e, 0x647568].map(
    (color) =>
      new THREE.MeshStandardMaterial({
        color,
        roughness: 0.9,
        metalness: 0.05,
        flatShading: true
      })
  );
  const zombieClothMats = [0x3b3d38, 0x473c35, 0x323b42, 0x454136].map(
    (color) =>
      new THREE.MeshStandardMaterial({
        color,
        roughness: 0.95,
        flatShading: true
      })
  );
  const zombieEyeMat = new THREE.MeshStandardMaterial({
    color: 0xd9f99d,
    emissive: 0x84cc16,
    emissiveIntensity: 1.25,
    roughness: 0.3
  });

  const zombieGeos = {
    thigh: new THREE.BoxGeometry(0.21, 0.42, 0.23),
    shin: new THREE.BoxGeometry(0.18, 0.4, 0.2),
    foot: new THREE.BoxGeometry(0.22, 0.12, 0.34),
    torso: new THREE.BoxGeometry(0.56, 0.7, 0.32),
    hunch: new THREE.DodecahedronGeometry(0.27, 0),
    head: new THREE.BoxGeometry(0.38, 0.39, 0.37),
    jaw: new THREE.BoxGeometry(0.25, 0.12, 0.24),
    eye: new THREE.BoxGeometry(0.065, 0.045, 0.04),
    upperArm: new THREE.BoxGeometry(0.16, 0.42, 0.16),
    forearm: new THREE.BoxGeometry(0.14, 0.42, 0.14)
  };

  function createZombie(variantIndex) {
    const root = new THREE.Group();
    root.rotation.order = 'YXZ';

    const skinMat = zombieSkinMats[variantIndex % zombieSkinMats.length];
    const clothMat = zombieClothMats[variantIndex % zombieClothMats.length];

    const bodyPivot = new THREE.Group();
    bodyPivot.position.y = 0.88;
    root.add(bodyPivot);

    // Articulated Legs (Hip -> Knee -> Foot for authentic uneven dragging gait)
    function makeZombieLeg(side) {
      const hip = new THREE.Group();
      hip.position.set(side * 0.16, 0, 0);

      const thigh = new THREE.Mesh(zombieGeos.thigh, clothMat);
      thigh.position.y = -0.2;
      thigh.castShadow = true;
      hip.add(thigh);

      const knee = new THREE.Group();
      knee.position.set(0, -0.42, 0);
      hip.add(knee);

      const shin = new THREE.Mesh(zombieGeos.shin, clothMat);
      shin.position.y = -0.2;
      shin.castShadow = true;
      knee.add(shin);

      const foot = new THREE.Mesh(zombieGeos.foot, matHazardBlack);
      foot.position.set(0, -0.41, 0.07);
      knee.add(foot);

      return { hip, knee };
    }

    const leftLeg = makeZombieLeg(-1);
    const rightLeg = makeZombieLeg(1);
    bodyPivot.add(leftLeg.hip, rightLeg.hip);

    // Hunched torso
    const torsoPivot = new THREE.Group();
    torsoPivot.rotation.x = 0.3;
    bodyPivot.add(torsoPivot);

    const torso = new THREE.Mesh(zombieGeos.torso, clothMat);
    torso.position.y = 0.36;
    torso.castShadow = true;
    torsoPivot.add(torso);

    const hunch = new THREE.Mesh(zombieGeos.hunch, clothMat);
    hunch.scale.set(1.18, 0.78, 0.92);
    hunch.position.set(0, 0.58, -0.1);
    torsoPivot.add(hunch);

    // Head with hinged slack jaw for eerie twitches
    const headPivot = new THREE.Group();
    headPivot.position.set(0, 0.77, 0.08);
    torsoPivot.add(headPivot);

    const head = new THREE.Mesh(zombieGeos.head, skinMat);
    head.position.y = 0.16;
    head.castShadow = true;
    headPivot.add(head);

    const jawPivot = new THREE.Group();
    jawPivot.position.set(0, 0.02, 0.02);
    headPivot.add(jawPivot);

    const jaw = new THREE.Mesh(zombieGeos.jaw, skinMat);
    jaw.position.set(0, -0.05, 0.09);
    jawPivot.add(jaw);

    const leftEye = new THREE.Mesh(zombieGeos.eye, zombieEyeMat);
    leftEye.position.set(-0.085, 0.21, 0.18);
    const rightEye = new THREE.Mesh(zombieGeos.eye, zombieEyeMat);
    rightEye.position.set(0.085, 0.21, 0.18);
    headPivot.add(leftEye, rightEye);

    // Articulated Outstretched Arms (Shoulder -> Elbow/Forearm)
    function makeZombieArm(side) {
      const shoulder = new THREE.Group();
      shoulder.position.set(side * 0.35, 0.62, 0.04);

      const upper = new THREE.Mesh(zombieGeos.upperArm, clothMat);
      upper.position.set(0, -0.18, 0.14);
      upper.rotation.x = side < 0 ? -1.25 : -1.14;
      upper.castShadow = true;
      shoulder.add(upper);

      const forearmPivot = new THREE.Group();
      forearmPivot.position.set(0, -0.22, 0.32);
      shoulder.add(forearmPivot);

      const fore = new THREE.Mesh(zombieGeos.forearm, skinMat);
      fore.position.set(-side * 0.02, -0.02, 0.18);
      fore.rotation.x = side < 0 ? -1.42 : -1.34;
      fore.castShadow = true;
      forearmPivot.add(fore);

      return { shoulder, forearmPivot };
    }

    const leftArm = makeZombieArm(-1);
    const rightArm = makeZombieArm(1);
    torsoPivot.add(leftArm.shoulder, rightArm.shoulder);

    const scale = 1.04 + (variantIndex % 4) * 0.045;
    root.scale.setScalar(scale);

    return {
      root,
      bodyPivot,
      torsoPivot,
      headPivot,
      jawPivot,
      leftLegPivot: leftLeg.hip,
      leftKneePivot: leftLeg.knee,
      rightLegPivot: rightLeg.hip,
      rightKneePivot: rightLeg.knee,
      leftArmPivot: leftArm.shoulder,
      leftForearmPivot: leftArm.forearmPivot,
      rightArmPivot: rightArm.shoulder,
      rightForearmPivot: rightArm.forearmPivot
    };
  }

  // 9 Zombie patrol definitions within East Wasteland (x: 26..50, z: -14..14)
  // Including a dense shambling horde around Ground Zero Crater (42, -2) & Collapsed Office Ruin (36, -8.5)
  const zombieConfigs = [
    // Original perimeter shamblers
    { cx: 30.5, cz: -1.5, rx: 3.6, rz: 4.5, speed: 0.24, phase: 0.0, dir: 1, wobble: 0.7, limpSide: 1 },
    { cx: 39.5, cz: -9.0, rx: 4.5, rz: 3.2, speed: 0.2, phase: 1.7, dir: -1, wobble: 0.9, limpSide: -1 },
    { cx: 31.8, cz: 7.2, rx: 3.4, rz: 3.8, speed: 0.22, phase: 3.1, dir: 1, wobble: 0.6, limpSide: 1 },
    { cx: 46.8, cz: 1.5, rx: 2.6, rz: 5.0, speed: 0.19, phase: 4.6, dir: -1, wobble: 0.8, limpSide: -1 },
    // Extra shamblers encircling Ground Zero Crater (42, -2)
    { cx: 38.6, cz: -1.4, rx: 2.9, rz: 3.2, speed: 0.23, phase: 0.85, dir: 1, wobble: 0.65, limpSide: 1 },
    { cx: 44.4, cz: -4.2, rx: 3.0, rz: 2.9, speed: 0.21, phase: 2.35, dir: -1, wobble: 0.75, limpSide: -1 },
    { cx: 42.4, cz: 2.8, rx: 3.1, rz: 2.5, speed: 0.25, phase: 5.1, dir: 1, wobble: 0.6, limpSide: 1 },
    // Extra shamblers stalking Collapsed Office Ruin (36, -8.5)
    { cx: 35.0, cz: -6.0, rx: 2.7, rz: 2.3, speed: 0.22, phase: 1.15, dir: 1, wobble: 0.55, limpSide: -1 },
    { cx: 32.8, cz: -10.8, rx: 2.9, rz: 2.4, speed: 0.19, phase: 3.85, dir: -1, wobble: 0.7, limpSide: 1 }
  ];

  const zombies = zombieConfigs.map((cfg, idx) => {
    const rig = createZombie(idx);
    group.add(rig.root);
    return { ...cfg, ...rig, gaitPhaseOffset: idx * 1.37 };
  });

  // =========================================================================
  // 2. GLOWING GHOULS (2 irradiated mutants, shared geometries)
  // =========================================================================
  const ghoulGeos = {
    legUpper: new THREE.BoxGeometry(0.18, 0.44, 0.2),
    legLower: new THREE.BoxGeometry(0.14, 0.46, 0.16),
    torso: new THREE.DodecahedronGeometry(0.36, 0),
    chestGlow: new THREE.OctahedronGeometry(0.16, 0),
    spineUnit: new THREE.ConeGeometry(1.0, 1.0, 5),
    aura: new THREE.SphereGeometry(0.65, 8, 6),
    skull: new THREE.DodecahedronGeometry(0.22, 0),
    eye: new THREE.BoxGeometry(0.07, 0.05, 0.05),
    armUpper: new THREE.BoxGeometry(0.14, 0.48, 0.15),
    armFore: new THREE.BoxGeometry(0.12, 0.48, 0.13),
    claws: new THREE.ConeGeometry(0.08, 0.22, 4)
  };

  function createGhoul(isLimePrimary) {
    const root = new THREE.Group();
    root.rotation.order = 'YXZ';

    const fleshMat = new THREE.MeshStandardMaterial({
      color: isLimePrimary ? 0x3b4739 : 0x3d334a,
      roughness: 0.8,
      metalness: 0.1,
      flatShading: true
    });
    const spinePrimaryColor = isLimePrimary ? 0xa3e635 : 0xc084fc;
    const spinePrimaryEmissive = isLimePrimary ? 0x65a30d : 0x9333ea;
    const spineAccentColor = isLimePrimary ? 0xc084fc : 0xa3e635;
    const spineAccentEmissive = isLimePrimary ? 0xa855f7 : 0x84cc16;

    const spineMatPrimary = new THREE.MeshStandardMaterial({
      color: spinePrimaryColor,
      emissive: spinePrimaryEmissive,
      emissiveIntensity: 2.1,
      roughness: 0.2,
      flatShading: true
    });
    const spineMatAccent = new THREE.MeshStandardMaterial({
      color: spineAccentColor,
      emissive: spineAccentEmissive,
      emissiveIntensity: 1.8,
      roughness: 0.25,
      flatShading: true
    });

    const bodyPivot = new THREE.Group();
    bodyPivot.position.y = 0.72;
    root.add(bodyPivot);

    const makeGhoulLeg = (xSign) => {
      const hip = new THREE.Group();
      hip.position.set(xSign * 0.22, 0.04, -0.06);
      const thigh = new THREE.Mesh(ghoulGeos.legUpper, fleshMat);
      thigh.position.set(0, -0.18, 0.08);
      thigh.rotation.x = -0.45;
      thigh.castShadow = true;
      const shin = new THREE.Mesh(ghoulGeos.legLower, fleshMat);
      shin.position.set(0, -0.5, 0.02);
      shin.rotation.x = 0.35;
      shin.castShadow = true;
      hip.add(thigh, shin);
      return hip;
    };

    const leftLegPivot = makeGhoulLeg(-1);
    const rightLegPivot = makeGhoulLeg(1);
    bodyPivot.add(leftLegPivot, rightLegPivot);

    const torsoPivot = new THREE.Group();
    torsoPivot.rotation.x = 0.62;
    bodyPivot.add(torsoPivot);

    const torso = new THREE.Mesh(ghoulGeos.torso, fleshMat);
    torso.scale.set(0.95, 1.3, 0.8);
    torso.position.set(0, 0.34, 0);
    torso.castShadow = true;
    torsoPivot.add(torso);

    const chestGlow = new THREE.Mesh(ghoulGeos.chestGlow, spineMatAccent);
    chestGlow.scale.set(1.1, 1.2, 0.5);
    chestGlow.position.set(0, 0.38, 0.24);
    torsoPivot.add(chestGlow);

    const spineCoords = [
      { y: 0.12, z: -0.26, h: 0.36, r: 0.08, tilt: -0.85, primary: true },
      { y: 0.3, z: -0.32, h: 0.52, r: 0.1, tilt: -0.7, primary: false },
      { y: 0.5, z: -0.3, h: 0.62, r: 0.11, tilt: -0.55, primary: true },
      { y: 0.68, z: -0.22, h: 0.44, r: 0.09, tilt: -0.4, primary: false }
    ];
    spineCoords.forEach((s) => {
      const crystal = new THREE.Mesh(
        ghoulGeos.spineUnit,
        s.primary ? spineMatPrimary : spineMatAccent
      );
      crystal.scale.set(s.r, s.h, s.r);
      crystal.position.set(0, s.y, s.z);
      crystal.rotation.x = s.tilt;
      torsoPivot.add(crystal);
    });

    const auraMat = new THREE.MeshBasicMaterial({
      color: spinePrimaryColor,
      transparent: true,
      opacity: 0.16,
      blending: THREE.AdditiveBlending,
      depthWrite: false
    });
    const aura = new THREE.Mesh(ghoulGeos.aura, auraMat);
    aura.position.set(0, 0.42, -0.18);
    torsoPivot.add(aura);

    const headPivot = new THREE.Group();
    headPivot.position.set(0, 0.78, 0.16);
    headPivot.rotation.x = -0.38;
    torsoPivot.add(headPivot);

    const skull = new THREE.Mesh(ghoulGeos.skull, fleshMat);
    skull.scale.set(0.95, 1.0, 1.2);
    skull.position.set(0, 0.08, 0.04);
    skull.castShadow = true;
    headPivot.add(skull);

    const leftEye = new THREE.Mesh(ghoulGeos.eye, spineMatPrimary);
    leftEye.position.set(-0.08, 0.11, 0.23);
    const rightEye = new THREE.Mesh(ghoulGeos.eye, spineMatPrimary);
    rightEye.position.set(0.08, 0.11, 0.23);
    headPivot.add(leftEye, rightEye);

    const makeGhoulArm = (xSign) => {
      const shoulder = new THREE.Group();
      shoulder.position.set(xSign * 0.36, 0.62, 0.08);
      const upper = new THREE.Mesh(ghoulGeos.armUpper, fleshMat);
      upper.position.set(0, -0.22, 0.1);
      upper.rotation.x = -0.55;
      upper.castShadow = true;
      const fore = new THREE.Mesh(ghoulGeos.armFore, fleshMat);
      fore.position.set(0, -0.56, 0.32);
      fore.rotation.x = -0.95;
      const claws = new THREE.Mesh(ghoulGeos.claws, spineMatPrimary);
      claws.position.set(0, -0.72, 0.56);
      claws.rotation.x = Math.PI * 0.5;
      shoulder.add(upper, fore, claws);
      return shoulder;
    };

    const leftArmPivot = makeGhoulArm(-1);
    const rightArmPivot = makeGhoulArm(1);
    torsoPivot.add(leftArmPivot, rightArmPivot);

    root.scale.setScalar(1.08);

    return {
      root,
      bodyPivot,
      torsoPivot,
      headPivot,
      leftLegPivot,
      rightLegPivot,
      leftArmPivot,
      rightArmPivot,
      spineMatPrimary,
      spineMatAccent,
      auraMat
    };
  }

  const ghoulConfigs = [
    {
      cx: 42,
      cz: -2,
      rx: 6.4,
      rz: 5.6,
      speed: 0.46,
      phase: 0.4,
      dir: 1,
      leapFreq: 0.55,
      leapHeight: 1.85,
      isLimePrimary: true
    },
    {
      cx: 35,
      cz: 9.8,
      rx: 4.6,
      rz: 3.8,
      speed: 0.52,
      phase: 2.8,
      dir: -1,
      leapFreq: 0.62,
      leapHeight: 1.55,
      isLimePrimary: false
    }
  ];

  const ghouls = ghoulConfigs.map((cfg) => {
    const rig = createGhoul(cfg.isLimePrimary);
    group.add(rig.root);
    return { ...cfg, ...rig };
  });

  // =========================================================================
  // 3. BUBBLING TOXIC BARREL CLUSTERS (all geometries shared)
  // =========================================================================
  const bubbles = [];
  const barrelGeo = new THREE.CylinderGeometry(0.32, 0.32, 0.92, 9);
  const hazardBandGeo = new THREE.CylinderGeometry(0.332, 0.332, 0.16, 9);
  const rimGeo = new THREE.TorusGeometry(0.31, 0.035, 6, 9);
  const sludgeTopGeo = new THREE.CylinderGeometry(0.28, 0.28, 0.05, 9);
  const spillGeo = new THREE.CylinderGeometry(0.68, 0.78, 0.04, 8);
  const bubbleGeo = new THREE.IcosahedronGeometry(0.08, 0);

  function addToxicBarrelCluster(cx, cz, seed) {
    const cluster = new THREE.Group();
    const baseY = getY(cx, cz);
    cluster.position.set(cx, baseY, cz);

    const uprightOffsets = [
      { dx: -0.38, dz: -0.18, open: true },
      { dx: 0.36, dz: -0.24, open: seed % 2 === 0 }
    ];

    uprightOffsets.forEach((b, i) => {
      const localY = getY(cx + b.dx, cz + b.dz) - baseY;
      const barrel = new THREE.Mesh(barrelGeo, i === 0 ? matRustedBarrel : matDarkSteel);
      barrel.position.set(b.dx, localY + 0.46, b.dz);
      barrel.rotation.y = seed + i * 1.1;
      barrel.castShadow = true;
      barrel.receiveShadow = true;
      cluster.add(barrel);

      const band = new THREE.Mesh(hazardBandGeo, matHazardYellow);
      band.position.set(b.dx, localY + 0.48, b.dz);
      cluster.add(band);

      const rim = new THREE.Mesh(rimGeo, matDarkSteel);
      rim.rotation.x = Math.PI * 0.5;
      rim.position.set(b.dx, localY + 0.92, b.dz);
      cluster.add(rim);

      if (b.open) {
        const sludge = new THREE.Mesh(sludgeTopGeo, matSludge);
        sludge.position.set(b.dx, localY + 0.89, b.dz);
        cluster.add(sludge);

        for (let k = 0; k < 3; k++) {
          const bub = new THREE.Mesh(bubbleGeo, matBubble);
          const angle = (k / 3) * Math.PI * 2 + seed;
          const bx = b.dx + Math.cos(angle) * 0.11;
          const bz = b.dz + Math.sin(angle) * 0.11;
          const by = localY + 0.92;
          bub.position.set(bx, by, bz);
          cluster.add(bub);
          bubbles.push({
            mesh: bub,
            baseY: by,
            phase: seed * 1.7 + i * 2.1 + k * 0.95,
            speed: 1.4 + (k % 3) * 0.35
          });
        }
      }
    });

    const tipDx = 0.08;
    const tipDz = 0.42;
    const tipLocalY = getY(cx + tipDx, cz + tipDz) - baseY;
    const tipped = new THREE.Mesh(barrelGeo, matRustedBarrel);
    tipped.position.set(tipDx, tipLocalY + 0.31, tipDz);
    tipped.rotation.set(Math.PI * 0.48, seed * 0.9, 0.35);
    tipped.castShadow = true;
    cluster.add(tipped);

    const spill = new THREE.Mesh(spillGeo, matSludge);
    spill.scale.set(1.2, 1, 0.85);
    spill.position.set(tipDx + 0.25, tipLocalY + 0.04, tipDz + 0.32);
    cluster.add(spill);

    for (let k = 0; k < 2; k++) {
      const bub = new THREE.Mesh(bubbleGeo, matBubble);
      const bx = tipDx + 0.15 + k * 0.24;
      const bz = tipDz + 0.26 + (k === 0 ? -0.08 : 0.14);
      const by = tipLocalY + 0.07;
      bub.position.set(bx, by, bz);
      cluster.add(bub);
      bubbles.push({
        mesh: bub,
        baseY: by,
        phase: seed + k * 1.8,
        speed: 1.15 + k * 0.3
      });
    }

    group.add(cluster);
  }

  const barrelClusterCoords = [
    [36.8, 4.4],
    [43.6, -6.2],
    [38.5, -3.4],
    [31.8, 10.6]
  ];
  barrelClusterCoords.forEach(([bx, bz], i) => addToxicBarrelCluster(bx, bz, i + 1));

  // =========================================================================
  // 4. RISING GREEN/VIOLET RADIATION VAPOR PUFFS
  // =========================================================================
  const vaporEmitters = [
    { x: 42.0, z: -2.0, spread: 2.4, maxRise: 6.2, violet: false },
    { x: 40.5, z: -0.6, spread: 1.8, maxRise: 5.5, violet: true },
    { x: 38.0, z: 3.0, spread: 1.4, maxRise: 4.4, violet: false },
    { x: 45.0, z: -7.0, spread: 1.5, maxRise: 4.6, violet: true },
    { x: 36.8, z: 4.4, spread: 0.9, maxRise: 3.6, violet: false },
    { x: 32.5, z: 10.2, spread: 1.0, maxRise: 3.8, violet: true }
  ];

  const vaporGeo = new THREE.DodecahedronGeometry(0.42, 0);
  const vaporPuffs = [];

  vaporEmitters.forEach((em, eIdx) => {
    const puffsPerEmitter = 5;
    for (let p = 0; p < puffsPerEmitter; p++) {
      const isViolet = (p + eIdx) % 2 === 0 ? em.violet : !em.violet;
      const mat = new THREE.MeshBasicMaterial({
        color: isViolet ? 0xc084fc : 0x4ade80,
        transparent: true,
        opacity: 0.35,
        depthWrite: false
      });
      const mesh = new THREE.Mesh(vaporGeo, mat);
      const angle = (p / puffsPerEmitter) * Math.PI * 2 + eIdx * 0.9;
      const dist = ((p % 3) + 0.4) * (em.spread * 0.33);
      const ox = em.x + Math.cos(angle) * dist;
      const oz = em.z + Math.sin(angle) * dist;
      const oy = getY(ox, oz) + 0.25;

      mesh.position.set(ox, oy, oz);
      group.add(mesh);

      vaporPuffs.push({
        mesh,
        mat,
        ox,
        oy,
        oz,
        maxRise: em.maxRise,
        speed: 0.16 + ((eIdx + p) % 4) * 0.035,
        phase: (p / puffsPerEmitter) + eIdx * 0.17,
        swirlRadius: 0.35 + (p % 3) * 0.22,
        swirlFreq: 1.1 + (p % 2) * 0.6
      });
    }
  });

  // =========================================================================
  // 5. FLICKERING YELLOW HAZARD BEACON AT BUNKER ENTRANCE
  // =========================================================================
  const beaconX = 33.2;
  const beaconZ = 9.2;
  const beaconY = getY(beaconX, beaconZ);

  const beaconGroup = new THREE.Group();
  beaconGroup.position.set(beaconX, beaconY, beaconZ);
  group.add(beaconGroup);

  const plinth = new THREE.Mesh(
    new THREE.CylinderGeometry(0.45, 0.58, 0.45, 6),
    matDarkSteel
  );
  plinth.position.y = 0.22;
  plinth.castShadow = true;
  plinth.receiveShadow = true;
  beaconGroup.add(plinth);

  const post = new THREE.Mesh(new THREE.CylinderGeometry(0.11, 0.14, 2.5, 8), matDarkSteel);
  post.position.y = 1.65;
  post.castShadow = true;
  beaconGroup.add(post);

  const beaconStripeGeo = new THREE.CylinderGeometry(0.135, 0.135, 0.16, 8);
  for (let s = 0; s < 3; s++) {
    const stripe = new THREE.Mesh(
      beaconStripeGeo,
      s % 2 === 0 ? matHazardYellow : matHazardBlack
    );
    stripe.position.y = 1.1 + s * 0.24;
    beaconGroup.add(stripe);
  }

  const lampBase = new THREE.Mesh(new THREE.CylinderGeometry(0.28, 0.22, 0.18, 8), matDarkSteel);
  lampBase.position.y = 2.95;
  beaconGroup.add(lampBase);

  const lampCap = new THREE.Mesh(new THREE.ConeGeometry(0.3, 0.18, 8), matDarkSteel);
  lampCap.position.y = 3.56;
  beaconGroup.add(lampCap);

  const domeMat = new THREE.MeshStandardMaterial({
    color: 0xfacc15,
    emissive: 0xf59e0b,
    emissiveIntensity: 2.0,
    transparent: true,
    opacity: 0.78,
    roughness: 0.15
  });
  const lampDome = new THREE.Mesh(new THREE.CylinderGeometry(0.23, 0.25, 0.44, 10), domeMat);
  lampDome.position.y = 3.25;
  beaconGroup.add(lampDome);

  const beaconRotor = new THREE.Group();
  beaconRotor.position.y = 3.25;
  beaconGroup.add(beaconRotor);

  const coreBulbMat = new THREE.MeshBasicMaterial({ color: 0xfef08a });
  const coreBulb = new THREE.Mesh(new THREE.OctahedronGeometry(0.14, 0), coreBulbMat);
  beaconRotor.add(coreBulb);

  const beamMat = new THREE.MeshBasicMaterial({
    color: 0xfacc15,
    transparent: true,
    opacity: 0.28,
    blending: THREE.AdditiveBlending,
    side: THREE.DoubleSide,
    depthWrite: false
  });

  const beamGeo = new THREE.ConeGeometry(1.15, 5.2, 10, 1, true);
  const beam1 = new THREE.Mesh(beamGeo, beamMat);
  beam1.rotation.z = Math.PI * 0.5;
  beam1.position.x = 2.6;
  const beam2 = new THREE.Mesh(beamGeo, beamMat);
  beam2.rotation.z = -Math.PI * 0.5;
  beam2.position.x = -2.6;
  beaconRotor.add(beam1, beam2);

  const beaconLight = new THREE.PointLight(0xfacc15, 4.0, 13, 1.8);
  beaconLight.position.y = 3.3;
  beaconGroup.add(beaconLight);

  // =========================================================================
  // 6. ZERO-ALLOCATION UPDATE LOOP
  // =========================================================================
  // Hoisted reusable scratch slots — zero per-frame heap allocations inside update(t)
  const _posPrev = { x: 0, z: 0 };
  const _posCurr = { x: 0, z: 0 };
  const _posNext = { x: 0, z: 0 };

  function clamp(val, min, max) {
    return val < min ? min : val > max ? max : val;
  }

  function wrapAngle(a) {
    let r = (a + Math.PI) % (Math.PI * 2);
    if (r < 0) r += Math.PI * 2;
    return r - Math.PI;
  }

  function lerp(a, b, alpha) {
    return a + (b - a) * alpha;
  }

  function evalZombiePos(z, theta, out) {
    out.x = clamp(z.cx + Math.cos(theta) * z.rx + Math.sin(theta * 2) * z.wobble, 26.5, 49.5);
    out.z = clamp(z.cz + Math.sin(theta) * z.rz + Math.cos(theta * 1.5) * (z.wobble * 0.7), -13.5, 13.5);
    return out;
  }

  function evalGhoulPos(g, theta, out) {
    out.x = clamp(g.cx + Math.cos(theta) * g.rx, 26.8, 49.5);
    out.z = clamp(g.cz + Math.sin(theta) * g.rz, -13.5, 13.8);
    return out;
  }

  function update(t) {
    const time = typeof t === 'number' ? t : 0;

    // --- Animate 9 Zombies (fluid uneven limb gait, dragging step & head twitch) ---
    for (let i = 0; i < zombies.length; i++) {
      const z = zombies[i];
      const w1 = 0.6 + (i % 5) * 0.08;
      const w2 = 1.44 + (i % 4) * 0.13;
      const p1 = z.phase + i * 0.9;
      const p2 = z.gaitPhaseOffset * 1.3;
      const a1 = 0.25;
      const a2 = 0.12;
      const speedMod = 1 + a1 * Math.cos(w1 * time + p1) + a2 * Math.cos(w2 * time + p2);
      const warpedTime =
        time +
        (a1 / w1) * Math.sin(w1 * time + p1) +
        (a2 / w2) * Math.sin(w2 * time + p2);

      const theta = warpedTime * z.speed * z.dir + z.phase;
      const eps = 0.06 * z.dir;
      evalZombiePos(z, theta - eps, _posPrev);
      evalZombiePos(z, theta, _posCurr);
      evalZombiePos(z, theta + eps, _posNext);

      const dx = _posNext.x - _posCurr.x;
      const dz = _posNext.z - _posCurr.z;
      const heading = Math.atan2(dx, dz);
      const prevHeading = Math.atan2(_posCurr.x - _posPrev.x, _posCurr.z - _posPrev.z);
      const turnRate = wrapAngle(heading - prevHeading) / 0.06;
      const bank = -Math.tanh(turnRate * 0.45) * 0.11;
      const turnLook = Math.tanh(turnRate * 0.45) * 0.18;

      const py = getY(_posCurr.x, _posCurr.z);
      z.root.position.set(_posCurr.x, py, _posCurr.z);
      z.root.rotation.y = heading;

      const stepLen = Math.hypot(dx, dz) || 1;
      const fx = dx / stepLen;
      const fz = dz / stepLen;
      const hFront = getY(_posCurr.x + fx * 0.65, _posCurr.z + fz * 0.65);
      const hBack = getY(_posCurr.x - fx * 0.65, _posCurr.z - fz * 0.65);
      z.root.rotation.x = clamp(-Math.atan2(hFront - hBack, 1.3) * 0.5, -0.24, 0.24);
      z.root.rotation.z = bank;

      // Fluid uneven stumbling gait: one strong stepping leg + one dragging injured leg
      const stride = warpedTime * 3.25 + z.gaitPhaseOffset;
      const strideAmp = 0.92 + (speedMod - 1) * 0.36;
      const s = Math.sin(stride);
      const c = Math.cos(stride);
      const limp = s + 0.38 * Math.sin(stride * 2.0 + 0.4);

      const leadHip = s * 0.62 * strideAmp;
      const leadKnee = Math.max(0, -c) * 0.72 * strideAmp + 0.06;
      const dragHip = -Math.sin(stride + 0.52) * 0.34 * strideAmp - 0.1;
      const dragKnee = 0.16 + Math.max(0, Math.sin(stride + 0.3)) * 0.22;

      if (z.limpSide >= 0) {
        // Left leg leads, right leg drags
        z.leftLegPivot.rotation.x = leadHip;
        z.leftKneePivot.rotation.x = leadKnee;
        z.rightLegPivot.rotation.x = dragHip;
        z.rightLegPivot.rotation.z = -0.07;
        z.rightKneePivot.rotation.x = dragKnee;
      } else {
        // Right leg leads, left leg drags
        z.rightLegPivot.rotation.x = leadHip;
        z.rightKneePivot.rotation.x = leadKnee;
        z.leftLegPivot.rotation.x = dragHip;
        z.leftLegPivot.rotation.z = 0.07;
        z.leftKneePivot.rotation.x = dragKnee;
      }

      // Asymmetric lurching pelvis drop, hunched pitch & uneven shoulder roll
      const stepDrop = Math.max(0, -s * z.limpSide) * 0.085;
      z.bodyPivot.position.y = 0.87 + Math.abs(s) * 0.075 * strideAmp - stepDrop;
      z.bodyPivot.rotation.z = limp * 0.125 * z.limpSide + z.limpSide * 0.045;
      z.bodyPivot.rotation.y = s * 0.085;
      z.torsoPivot.rotation.x = 0.3 + Math.sin(stride * 2.0 - 0.3) * 0.095 + (speedMod - 1) * 0.1;
      z.torsoPivot.rotation.y = Math.sin(stride - 0.45) * 0.08 + turnLook * 0.18;
      z.torsoPivot.rotation.z = limp * 0.06 * z.limpSide;

      // Outstretched grasping arms with lagged forearm reach & uneven twitch sway
      z.leftArmPivot.rotation.x = Math.sin(stride + 0.65) * 0.22 * strideAmp;
      z.rightArmPivot.rotation.x = -Math.sin(stride + 0.15) * 0.25 * strideAmp;
      z.leftArmPivot.rotation.z = -0.08 + Math.cos(stride * 0.9) * 0.09;
      z.rightArmPivot.rotation.z = 0.08 - Math.cos(stride * 1.1) * 0.1;
      z.leftForearmPivot.rotation.x = Math.sin(stride - 0.3) * 0.18;
      z.rightForearmPivot.rotation.x = -Math.sin(stride - 0.1) * 0.22;

      // Eerie crooked head tilt + periodic sharp neurotic undead head twitch & jaw chatter
      const twitchGate = Math.pow(Math.max(0, Math.sin(time * 0.88 + i * 2.13)), 10);
      const twitchSpasm = Math.sin(time * 27.0 + i * 3.7) * twitchGate;
      const twitchYaw = Math.cos(time * 21.5 + i * 1.9) * twitchGate;

      z.headPivot.rotation.y = turnLook * 0.65 + Math.sin(time * 1.15 + i * 2.3) * 0.16 + twitchYaw * 0.26;
      z.headPivot.rotation.z = -bank * 0.3 + z.limpSide * 0.1 + Math.sin(time * 1.65 + i) * 0.16 + twitchSpasm * 0.34;
      z.headPivot.rotation.x = Math.sin(stride * 2.0) * 0.09 + Math.sin(time * 1.3 + i * 1.7) * 0.06 - twitchGate * 0.14;
      z.jawPivot.rotation.x = 0.16 + Math.abs(Math.sin(stride)) * 0.08 + twitchGate * (0.2 + Math.abs(twitchSpasm) * 0.18);
    }

    // --- Animate 2 Glowing Ghouls (prowl/leap cycles + spine pulse) ---
    for (let i = 0; i < ghouls.length; i++) {
      const g = ghouls[i];
      const w1 = 0.72 + i * 0.11;
      const w2 = 1.55 + i * 0.17;
      const p1 = g.phase + i * 1.2;
      const p2 = g.phase * 1.8 + 0.5;
      const a1 = 0.2;
      const a2 = 0.09;
      const speedMod = 1 + a1 * Math.cos(w1 * time + p1) + a2 * Math.cos(w2 * time + p2);
      const warpedTime =
        time +
        (a1 / w1) * Math.sin(w1 * time + p1) +
        (a2 / w2) * Math.sin(w2 * time + p2);

      const theta = warpedTime * g.speed * g.dir + g.phase;
      const eps = 0.06 * g.dir;
      evalGhoulPos(g, theta - eps, _posPrev);
      evalGhoulPos(g, theta, _posCurr);
      evalGhoulPos(g, theta + eps, _posNext);

      const dx = _posNext.x - _posCurr.x;
      const dz = _posNext.z - _posCurr.z;
      const heading = Math.atan2(dx, dz);
      const prevHeading = Math.atan2(_posCurr.x - _posPrev.x, _posCurr.z - _posPrev.z);
      const turnRate = wrapAngle(heading - prevHeading) / 0.06;
      const bank = -Math.tanh(turnRate * 0.5) * 0.22;
      const turnLook = Math.tanh(turnRate * 0.5) * 0.24;

      const cycle = ((time * g.leapFreq + i * 0.5) % 1.0 + 1.0) % 1.0;
      let leapY = 0;
      let leapBlend = 0;
      let leapPitch = 0;
      if (cycle > 0.65) {
        const lp = (cycle - 0.65) / 0.35;
        const arc = Math.sin(lp * Math.PI);
        leapY = arc * g.leapHeight;
        leapBlend = Math.pow(arc, 0.55);
        leapPitch = -Math.cos(lp * Math.PI) * 0.26 * arc;
      }

      const py = getY(_posCurr.x, _posCurr.z) + leapY;
      g.root.position.set(_posCurr.x, py, _posCurr.z);
      g.root.rotation.y = heading;

      const stepLen = Math.hypot(dx, dz) || 1;
      const fx = dx / stepLen;
      const fz = dz / stepLen;
      const hFront = getY(_posCurr.x + fx * 0.7, _posCurr.z + fz * 0.7);
      const hBack = getY(_posCurr.x - fx * 0.7, _posCurr.z - fz * 0.7);
      const slopePitch = clamp(-Math.atan2(hFront - hBack, 1.4) * 0.55, -0.26, 0.26);
      g.root.rotation.x = slopePitch * (1 - leapBlend) + leapPitch;
      g.root.rotation.z = bank;

      const prowl = warpedTime * 6.8 + i * 2.1;
      const strideAmp = 0.9 + (speedMod - 1) * 0.4;
      const prowlTorsoX = 0.58 + Math.sin(prowl * 2.0) * 0.065 + (speedMod - 1) * 0.1;
      const prowlLeftLegX = Math.sin(prowl) * 0.68 * strideAmp;
      const prowlRightLegX = -Math.sin(prowl) * 0.68 * strideAmp;
      const prowlLeftArmX = -Math.sin(prowl) * 0.58 * strideAmp - 0.25;
      const prowlRightArmX = Math.sin(prowl) * 0.58 * strideAmp - 0.25;
      const prowlBodyY = 0.68 + Math.abs(Math.sin(prowl)) * 0.09 * strideAmp;

      g.torsoPivot.rotation.x = lerp(prowlTorsoX, 0.85, leapBlend);
      g.torsoPivot.rotation.y = Math.sin(prowl) * 0.1 * (1 - leapBlend) + turnLook * 0.18;
      g.torsoPivot.rotation.z = Math.sin(prowl) * 0.075 * (1 - leapBlend);
      g.leftLegPivot.rotation.x = lerp(prowlLeftLegX, 0.65, leapBlend);
      g.rightLegPivot.rotation.x = lerp(prowlRightLegX, 0.65, leapBlend);
      g.leftArmPivot.rotation.x = lerp(prowlLeftArmX, -0.95, leapBlend);
      g.rightArmPivot.rotation.x = lerp(prowlRightArmX, -0.95, leapBlend);
      g.bodyPivot.position.y = lerp(prowlBodyY, 0.78, leapBlend);

      g.headPivot.rotation.y = turnLook * 0.8 + Math.sin(time * 2.1 + i * 2.7) * 0.15;
      g.headPivot.rotation.x = -0.38 - leapBlend * 0.2 + Math.sin(prowl * 2.0) * 0.045 * (1 - leapBlend);
      g.headPivot.rotation.z = -bank * 0.4 + Math.sin(time * 1.9 + i * 1.8) * 0.06;

      const pulse = 0.5 + 0.5 * Math.sin(time * 4.4 + i * 1.9);
      const leapBoost = leapBlend * 1.1;
      g.spineMatPrimary.emissiveIntensity = 1.6 + pulse * 1.5 + leapBoost;
      g.spineMatAccent.emissiveIntensity = 1.3 + (1 - pulse) * 1.4 + leapBoost * 0.7;
      g.auraMat.opacity = 0.11 + pulse * 0.12 + leapBlend * 0.08;
    }

    // --- Animate Bubbling Toxic Barrels ---
    for (let i = 0; i < bubbles.length; i++) {
      const b = bubbles[i];
      const life = (time * b.speed + b.phase) % 1.0;
      const s = life < 0.85 ? 0.35 + (life / 0.85) * 1.05 : (1.0 - life) / 0.15 * 1.4;
      b.mesh.scale.setScalar(Math.max(0.01, s));
      b.mesh.position.y = b.baseY + life * 0.18;
    }

    // --- Animate Rising Green/Violet Radiation Vapor Puffs ---
    for (let i = 0; i < vaporPuffs.length; i++) {
      const v = vaporPuffs[i];
      const life = (time * v.speed + v.phase) % 1.0;
      const swirlAngle = time * v.swirlFreq + v.phase * 6.28;
      const drift = v.swirlRadius * (0.4 + life);

      v.mesh.position.set(
        v.ox + Math.cos(swirlAngle) * drift,
        v.oy + life * v.maxRise,
        v.oz + Math.sin(swirlAngle) * drift
      );
      const scale = 0.45 + life * 1.55;
      v.mesh.scale.setScalar(scale);
      v.mesh.rotation.y = time * 0.5 + i;
      v.mesh.rotation.x = time * 0.35 + i * 0.5;

      const fadeIn = Math.min(1, life / 0.2);
      const fadeOut = Math.max(0, 1 - Math.max(0, life - 0.55) / 0.45);
      v.mat.opacity = 0.34 * fadeIn * fadeOut;
    }

    // --- Animate Flickering Yellow Hazard Beacon ---
    beaconRotor.rotation.y = time * 3.4;

    const flickerWave =
      Math.sin(time * 19.0) * Math.sin(time * 7.3) +
      0.5 * Math.sin(time * 43.0);
    const sputter = flickerWave < -0.95 ? 0.22 : 1.0;
    const pulse = 0.85 + 0.15 * Math.sin(time * 6.8);
    const power = sputter * pulse;

    beaconLight.intensity = 4.4 * power;
    domeMat.emissiveIntensity = 2.2 * power;
    beamMat.opacity = 0.28 * power;
  }

  // Initialize poses at t = 0 so static first frame is grounded and posed
  update(0);

  if (scene) {
    scene.add(group);
  }

  return { group, update };
}
