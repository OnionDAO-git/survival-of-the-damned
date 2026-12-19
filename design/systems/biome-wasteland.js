// Radioactive Wasteland Biome System (East: x 26..50, z -14..14)
// Procedural Zombies, Glowing Ghouls, Bubbling Toxic Barrels,
// Rising Radiation Vapor Puffs, and Bunker Hazard Beacon.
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
  // 1. PROCEDURAL ZOMBIES (4 hunched grey-green shamblers)
  // =========================================================================
  function createZombie(variantIndex) {
    const root = new THREE.Group();
    root.rotation.order = 'YXZ';
    const skinTones = [0x6e7f68, 0x5f705c, 0x76856e, 0x647568];
    const clothTones = [0x3b3d38, 0x473c35, 0x323b42, 0x454136];

    const skinMat = new THREE.MeshStandardMaterial({
      color: skinTones[variantIndex % skinTones.length],
      roughness: 0.9,
      metalness: 0.05,
      flatShading: true
    });
    const clothMat = new THREE.MeshStandardMaterial({
      color: clothTones[variantIndex % clothTones.length],
      roughness: 0.95,
      flatShading: true
    });
    const eyeMat = new THREE.MeshStandardMaterial({
      color: 0xd9f99d,
      emissive: 0x84cc16,
      emissiveIntensity: 1.1,
      roughness: 0.3
    });

    const bodyPivot = new THREE.Group();
    bodyPivot.position.y = 0.88;
    root.add(bodyPivot);

    // Legs (pivoted at hips)
    const legGeo = new THREE.BoxGeometry(0.2, 0.78, 0.22);
    const footGeo = new THREE.BoxGeometry(0.22, 0.12, 0.32);

    const leftLegPivot = new THREE.Group();
    leftLegPivot.position.set(-0.16, 0, 0);
    const leftLeg = new THREE.Mesh(legGeo, clothMat);
    leftLeg.position.y = -0.39;
    leftLeg.castShadow = true;
    const leftFoot = new THREE.Mesh(footGeo, matHazardBlack);
    leftFoot.position.set(0, -0.8, 0.06);
    leftLegPivot.add(leftLeg, leftFoot);
    bodyPivot.add(leftLegPivot);

    const rightLegPivot = new THREE.Group();
    rightLegPivot.position.set(0.16, 0, 0);
    const rightLeg = new THREE.Mesh(legGeo, clothMat);
    rightLeg.position.y = -0.39;
    rightLeg.castShadow = true;
    const rightFoot = new THREE.Mesh(footGeo, matHazardBlack);
    rightFoot.position.set(0, -0.8, 0.06);
    rightLegPivot.add(rightLeg, rightFoot);
    bodyPivot.add(rightLegPivot);

    // Hunched torso
    const torsoPivot = new THREE.Group();
    torsoPivot.rotation.x = 0.28; // characteristic hunched forward lean
    bodyPivot.add(torsoPivot);

    const torso = new THREE.Mesh(new THREE.BoxGeometry(0.54, 0.68, 0.3), clothMat);
    torso.position.y = 0.36;
    torso.castShadow = true;
    torsoPivot.add(torso);

    // Hunched upper back / ragged shoulder ridge
    const hunch = new THREE.Mesh(new THREE.DodecahedronGeometry(0.26, 0), clothMat);
    hunch.scale.set(1.15, 0.75, 0.9);
    hunch.position.set(0, 0.56, -0.1);
    torsoPivot.add(hunch);

    // Head
    const headPivot = new THREE.Group();
    headPivot.position.set(0, 0.76, 0.08);
    torsoPivot.add(headPivot);

    const head = new THREE.Mesh(new THREE.BoxGeometry(0.36, 0.38, 0.36), skinMat);
    head.position.y = 0.16;
    head.castShadow = true;
    headPivot.add(head);

    // Slack jaw
    const jaw = new THREE.Mesh(new THREE.BoxGeometry(0.24, 0.11, 0.22), skinMat);
    jaw.position.set(0, -0.02, 0.1);
    jaw.rotation.x = 0.22;
    headPivot.add(jaw);

    // Pale sickly eyes
    const eyeGeo = new THREE.BoxGeometry(0.06, 0.04, 0.04);
    const leftEye = new THREE.Mesh(eyeGeo, eyeMat);
    leftEye.position.set(-0.08, 0.2, 0.175);
    const rightEye = new THREE.Mesh(eyeGeo, eyeMat);
    rightEye.position.set(0.08, 0.2, 0.175);
    headPivot.add(leftEye, rightEye);

    // Outstretched arms
    const upperArmGeo = new THREE.BoxGeometry(0.16, 0.42, 0.16);
    const forearmGeo = new THREE.BoxGeometry(0.14, 0.4, 0.14);

    const leftArmPivot = new THREE.Group();
    leftArmPivot.position.set(-0.34, 0.62, 0.04);
    const leftUpper = new THREE.Mesh(upperArmGeo, clothMat);
    leftUpper.position.set(0, -0.18, 0.12);
    leftUpper.rotation.x = -1.25;
    const leftFore = new THREE.Mesh(forearmGeo, skinMat);
    leftFore.position.set(0.02, -0.24, 0.46);
    leftFore.rotation.x = -1.45;
    leftArmPivot.add(leftUpper, leftFore);
    torsoPivot.add(leftArmPivot);

    const rightArmPivot = new THREE.Group();
    rightArmPivot.position.set(0.34, 0.62, 0.04);
    const rightUpper = new THREE.Mesh(upperArmGeo, clothMat);
    rightUpper.position.set(0, -0.18, 0.12);
    rightUpper.rotation.x = -1.15;
    const rightFore = new THREE.Mesh(forearmGeo, skinMat);
    rightFore.position.set(-0.02, -0.26, 0.46);
    rightFore.rotation.x = -1.35;
    rightArmPivot.add(rightUpper, rightFore);
    torsoPivot.add(rightArmPivot);

    const scale = 0.96 + (variantIndex % 3) * 0.07;
    root.scale.setScalar(scale);

    return {
      root,
      bodyPivot,
      torsoPivot,
      headPivot,
      leftLegPivot,
      rightLegPivot,
      leftArmPivot,
      rightArmPivot
    };
  }

  // 4 Zombie patrol definitions within East Wasteland (x: 26..50, z: -14..14)
  const zombieConfigs = [
    { cx: 30.5, cz: -1.5, rx: 3.6, rz: 4.5, speed: 0.24, phase: 0.0, dir: 1, wobble: 0.7 },
    { cx: 39.5, cz: -9.0, rx: 4.5, rz: 3.2, speed: 0.2, phase: 1.7, dir: -1, wobble: 0.9 },
    { cx: 31.8, cz: 7.2, rx: 3.4, rz: 3.8, speed: 0.22, phase: 3.1, dir: 1, wobble: 0.6 },
    { cx: 46.8, cz: 1.5, rx: 2.6, rz: 5.0, speed: 0.19, phase: 4.6, dir: -1, wobble: 0.8 }
  ];

  const zombies = zombieConfigs.map((cfg, idx) => {
    const rig = createZombie(idx);
    group.add(rig.root);
    return { ...cfg, ...rig, gaitPhaseOffset: idx * 1.45 };
  });

  // =========================================================================
  // 2. GLOWING GHOULS (2 irradiated mutants with lime/violet emissive spines)
  // =========================================================================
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

    // Crouched feral legs
    const legUpperGeo = new THREE.BoxGeometry(0.18, 0.44, 0.2);
    const legLowerGeo = new THREE.BoxGeometry(0.14, 0.46, 0.16);

    const makeGhoulLeg = (xSign) => {
      const hip = new THREE.Group();
      hip.position.set(xSign * 0.22, 0.04, -0.06);
      const thigh = new THREE.Mesh(legUpperGeo, fleshMat);
      thigh.position.set(0, -0.18, 0.08);
      thigh.rotation.x = -0.45;
      thigh.castShadow = true;
      const shin = new THREE.Mesh(legLowerGeo, fleshMat);
      shin.position.set(0, -0.5, 0.02);
      shin.rotation.x = 0.35;
      shin.castShadow = true;
      hip.add(thigh, shin);
      return hip;
    };

    const leftLegPivot = makeGhoulLeg(-1);
    const rightLegPivot = makeGhoulLeg(1);
    bodyPivot.add(leftLegPivot, rightLegPivot);

    // Deeply hunched mutant torso
    const torsoPivot = new THREE.Group();
    torsoPivot.rotation.x = 0.62;
    bodyPivot.add(torsoPivot);

    const torso = new THREE.Mesh(new THREE.DodecahedronGeometry(0.36, 0), fleshMat);
    torso.scale.set(0.95, 1.3, 0.8);
    torso.position.set(0, 0.34, 0);
    torso.castShadow = true;
    torsoPivot.add(torso);

    // Glowing irradiated chest core
    const chestGlow = new THREE.Mesh(new THREE.OctahedronGeometry(0.16, 0), spineMatAccent);
    chestGlow.scale.set(1.1, 1.2, 0.5);
    chestGlow.position.set(0, 0.38, 0.24);
    torsoPivot.add(chestGlow);

    // Emissive lime/violet dorsal spines along the hunched back
    const spineCoords = [
      { y: 0.12, z: -0.26, h: 0.36, r: 0.08, tilt: -0.85, primary: true },
      { y: 0.3, z: -0.32, h: 0.52, r: 0.1, tilt: -0.7, primary: false },
      { y: 0.5, z: -0.3, h: 0.62, r: 0.11, tilt: -0.55, primary: true },
      { y: 0.68, z: -0.22, h: 0.44, r: 0.09, tilt: -0.4, primary: false }
    ];
    spineCoords.forEach((s) => {
      const crystal = new THREE.Mesh(
        new THREE.ConeGeometry(s.r, s.h, 5),
        s.primary ? spineMatPrimary : spineMatAccent
      );
      crystal.position.set(0, s.y, s.z);
      crystal.rotation.x = s.tilt;
      torsoPivot.add(crystal);
    });

    // Translucent radial glow shell around spine ridge
    const auraMat = new THREE.MeshBasicMaterial({
      color: spinePrimaryColor,
      transparent: true,
      opacity: 0.16,
      blending: THREE.AdditiveBlending,
      depthWrite: false
    });
    const aura = new THREE.Mesh(new THREE.SphereGeometry(0.65, 8, 6), auraMat);
    aura.position.set(0, 0.42, -0.18);
    torsoPivot.add(aura);

    // Feral head with glowing eyes
    const headPivot = new THREE.Group();
    headPivot.position.set(0, 0.78, 0.16);
    headPivot.rotation.x = -0.38;
    torsoPivot.add(headPivot);

    const skull = new THREE.Mesh(new THREE.DodecahedronGeometry(0.22, 0), fleshMat);
    skull.scale.set(0.95, 1.0, 1.2);
    skull.position.set(0, 0.08, 0.04);
    skull.castShadow = true;
    headPivot.add(skull);

    const eyeGeo = new THREE.BoxGeometry(0.07, 0.05, 0.05);
    const leftEye = new THREE.Mesh(eyeGeo, spineMatPrimary);
    leftEye.position.set(-0.08, 0.11, 0.23);
    const rightEye = new THREE.Mesh(eyeGeo, spineMatPrimary);
    rightEye.position.set(0.08, 0.11, 0.23);
    headPivot.add(leftEye, rightEye);

    // Long clawed predatory arms
    const makeGhoulArm = (xSign) => {
      const shoulder = new THREE.Group();
      shoulder.position.set(xSign * 0.36, 0.62, 0.08);
      const upper = new THREE.Mesh(new THREE.BoxGeometry(0.14, 0.48, 0.15), fleshMat);
      upper.position.set(0, -0.22, 0.1);
      upper.rotation.x = -0.55;
      upper.castShadow = true;
      const fore = new THREE.Mesh(new THREE.BoxGeometry(0.12, 0.48, 0.13), fleshMat);
      fore.position.set(0, -0.56, 0.32);
      fore.rotation.x = -0.95;
      const claws = new THREE.Mesh(new THREE.ConeGeometry(0.08, 0.22, 4), spineMatPrimary);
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

  // Ghoul 0 circles Ground Zero Crater (42, -2); Ghoul 1 circles Sector-4 Bunker (35, 11)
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
  // 3. BUBBLING TOXIC BARREL CLUSTERS
  // =========================================================================
  const bubbles = [];
  const barrelGeo = new THREE.CylinderGeometry(0.32, 0.32, 0.92, 9);
  const rimGeo = new THREE.TorusGeometry(0.31, 0.035, 6, 9);
  const sludgeTopGeo = new THREE.CylinderGeometry(0.28, 0.28, 0.05, 9);
  const bubbleGeo = new THREE.IcosahedronGeometry(0.08, 0);

  function addToxicBarrelCluster(cx, cz, seed) {
    const cluster = new THREE.Group();
    const baseY = getY(cx, cz);
    cluster.position.set(cx, baseY, cz);

    // 2 upright barrels + 1 tipped leaking barrel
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

      // Yellow hazard band around middle of drum
      const band = new THREE.Mesh(
        new THREE.CylinderGeometry(0.332, 0.332, 0.16, 9),
        matHazardYellow
      );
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

        // 3 animated toxic bubbles per open barrel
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

    // Tipped leaking drum + toxic ground spill
    const tipDx = 0.08;
    const tipDz = 0.42;
    const tipLocalY = getY(cx + tipDx, cz + tipDz) - baseY;
    const tipped = new THREE.Mesh(barrelGeo, matRustedBarrel);
    tipped.position.set(tipDx, tipLocalY + 0.31, tipDz);
    tipped.rotation.set(Math.PI * 0.48, seed * 0.9, 0.35);
    tipped.castShadow = true;
    cluster.add(tipped);

    const spill = new THREE.Mesh(
      new THREE.CylinderGeometry(0.68, 0.78, 0.04, 8),
      matSludge
    );
    spill.scale.set(1.2, 1, 0.85);
    spill.position.set(tipDx + 0.25, tipLocalY + 0.04, tipDz + 0.32);
    cluster.add(spill);

    // 2 bubbles rising from the spilled puddle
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
    [36.8, 4.4],   // Near radioactive puddle 1
    [43.6, -6.2],  // Near radioactive puddle 2
    [38.5, -3.4],  // Ground Zero Crater west rim
    [31.8, 10.6]   // Sector-4 Bunker flank
  ];
  barrelClusterCoords.forEach(([bx, bz], i) => addToxicBarrelCluster(bx, bz, i + 1));

  // =========================================================================
  // 4. RISING GREEN/VIOLET RADIATION VAPOR PUFFS
  // =========================================================================
  const vaporEmitters = [
    { x: 42.0, z: -2.0, spread: 2.4, maxRise: 6.2, violet: false }, // Ground Zero Crater center
    { x: 40.5, z: -0.6, spread: 1.8, maxRise: 5.5, violet: true },  // Crater fissure
    { x: 38.0, z: 3.0, spread: 1.4, maxRise: 4.4, violet: false },  // Radioactive puddle 1
    { x: 45.0, z: -7.0, spread: 1.5, maxRise: 4.6, violet: true },  // Radioactive puddle 2
    { x: 36.8, z: 4.4, spread: 0.9, maxRise: 3.6, violet: false },  // Barrel cluster 1
    { x: 32.5, z: 10.2, spread: 1.0, maxRise: 3.8, violet: true }   // Bunker vent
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

  // Concrete plinth base
  const plinth = new THREE.Mesh(
    new THREE.CylinderGeometry(0.45, 0.58, 0.45, 6),
    matDarkSteel
  );
  plinth.position.y = 0.22;
  plinth.castShadow = true;
  plinth.receiveShadow = true;
  beaconGroup.add(plinth);

  // Steel post with caution stripes
  const post = new THREE.Mesh(new THREE.CylinderGeometry(0.11, 0.14, 2.5, 8), matDarkSteel);
  post.position.y = 1.65;
  post.castShadow = true;
  beaconGroup.add(post);

  for (let s = 0; s < 3; s++) {
    const stripe = new THREE.Mesh(
      new THREE.CylinderGeometry(0.135, 0.135, 0.16, 8),
      s % 2 === 0 ? matHazardYellow : matHazardBlack
    );
    stripe.position.y = 1.1 + s * 0.24;
    beaconGroup.add(stripe);
  }

  // Lamp housing collar & cap
  const lampBase = new THREE.Mesh(new THREE.CylinderGeometry(0.28, 0.22, 0.18, 8), matDarkSteel);
  lampBase.position.y = 2.95;
  beaconGroup.add(lampBase);

  const lampCap = new THREE.Mesh(new THREE.ConeGeometry(0.3, 0.18, 8), matDarkSteel);
  lampCap.position.y = 3.56;
  beaconGroup.add(lampCap);

  // Amber glass dome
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

  // Rotating dual-beam reflector & volumetric additive yellow beams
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

  // Local flickering hazard point light
  const beaconLight = new THREE.PointLight(0xfacc15, 4.0, 13, 1.8);
  beaconLight.position.y = 3.3;
  beaconGroup.add(beaconLight);

  // =========================================================================
  // 6. UPDATE LOOP
  // =========================================================================
  function clamp(val, min, max) {
    return val < min ? min : val > max ? max : val;
  }

  function wrapAngle(a) {
    let r = (a + Math.PI) % (Math.PI * 2);
    if (r < 0) r += Math.PI * 2;
    return r - Math.PI;
  }

  function lerp(a, b, t) {
    return a + (b - a) * t;
  }

  function evalZombiePos(z, theta) {
    return {
      x: clamp(z.cx + Math.cos(theta) * z.rx + Math.sin(theta * 2) * z.wobble, 26.5, 49.5),
      z: clamp(z.cz + Math.sin(theta) * z.rz + Math.cos(theta * 1.5) * (z.wobble * 0.7), -13.5, 13.5)
    };
  }

  function evalGhoulPos(g, theta) {
    return {
      x: clamp(g.cx + Math.cos(theta) * g.rx, 26.8, 49.5),
      z: clamp(g.cz + Math.sin(theta) * g.rz, -13.5, 13.8)
    };
  }

  function update(t) {
    const time = typeof t === 'number' ? t : 0;

    // --- Animate 4 Zombies (patrol + uneven stumbling shamble) ---
    for (let i = 0; i < zombies.length; i++) {
      const z = zombies[i];
      // Uneven organic shambling speed modulation (hesitations & lurches)
      const w1 = 0.62 + i * 0.09;
      const w2 = 1.48 + i * 0.13;
      const p1 = z.phase + i * 0.9;
      const p2 = z.gaitPhaseOffset * 1.3;
      const a1 = 0.24;
      const a2 = 0.11;
      const speedMod = 1 + a1 * Math.cos(w1 * time + p1) + a2 * Math.cos(w2 * time + p2);
      const warpedTime =
        time +
        (a1 / w1) * Math.sin(w1 * time + p1) +
        (a2 / w2) * Math.sin(w2 * time + p2);

      const theta = warpedTime * z.speed * z.dir + z.phase;
      const eps = 0.06 * z.dir;
      const prev = evalZombiePos(z, theta - eps);
      const curr = evalZombiePos(z, theta);
      const next = evalZombiePos(z, theta + eps);

      const dx = next.x - curr.x;
      const dz = next.z - curr.z;
      const heading = Math.atan2(dx, dz);
      const prevHeading = Math.atan2(curr.x - prev.x, curr.z - prev.z);
      const turnRate = wrapAngle(heading - prevHeading) / 0.06;
      const bank = -Math.tanh(turnRate * 0.45) * 0.11;
      const turnLook = Math.tanh(turnRate * 0.45) * 0.18;

      const py = getY(curr.x, curr.z);
      z.root.position.set(curr.x, py, curr.z);
      z.root.rotation.y = heading;

      // Subtle terrain slope pitch & shambling banking into turns
      const stepLen = Math.hypot(dx, dz) || 1;
      const fx = dx / stepLen;
      const fz = dz / stepLen;
      const hFront = getY(curr.x + fx * 0.65, curr.z + fz * 0.65);
      const hBack = getY(curr.x - fx * 0.65, curr.z - fz * 0.65);
      z.root.rotation.x = clamp(-Math.atan2(hFront - hBack, 1.3) * 0.5, -0.24, 0.24);
      z.root.rotation.z = bank;

      // Uneven stumbling gait coupled to instantaneous shambling speed
      const stride = warpedTime * 3.1 + z.gaitPhaseOffset;
      const strideAmp = 0.9 + (speedMod - 1) * 0.35;
      const limp = Math.sin(stride) + 0.35 * Math.sin(stride * 2.0);
      z.leftLegPivot.rotation.x = Math.sin(stride) * 0.52 * strideAmp;
      z.rightLegPivot.rotation.x = -Math.sin(stride + 0.45) * 0.34 * strideAmp - 0.08; // dragging leg

      // Torso lurch, pitch & shambling sway
      z.bodyPivot.position.y = 0.86 + Math.abs(Math.sin(stride)) * 0.07 * strideAmp;
      z.bodyPivot.rotation.z = limp * 0.11;
      z.bodyPivot.rotation.y = Math.sin(stride) * 0.07;
      z.torsoPivot.rotation.x = 0.28 + Math.sin(stride * 2.0) * 0.075 + (speedMod - 1) * 0.09;
      z.torsoPivot.rotation.y = Math.sin(stride - 0.4) * 0.06 + turnLook * 0.18;

      // Outstretched arms sway unevenly
      z.leftArmPivot.rotation.x = Math.sin(stride + 0.6) * 0.17 * strideAmp;
      z.rightArmPivot.rotation.x = -Math.sin(stride + 0.2) * 0.19 * strideAmp;
      z.leftArmPivot.rotation.z = -0.06 + Math.cos(stride) * 0.07;
      z.rightArmPivot.rotation.z = 0.06 - Math.cos(stride) * 0.07;

      // Twitchy head tilt, sway & subtle look-ahead
      z.headPivot.rotation.y = turnLook * 0.65 + Math.sin(time * 1.15 + i * 2.3) * 0.14;
      z.headPivot.rotation.z = -bank * 0.3 + Math.sin(time * 1.7 + i) * 0.18;
      z.headPivot.rotation.x = Math.sin(stride * 2.0) * 0.08 + Math.sin(time * 1.3 + i * 1.7) * 0.05;
    }

    // --- Animate 2 Glowing Ghouls (prowl/leap cycles + spine pulse) ---
    for (let i = 0; i < ghouls.length; i++) {
      const g = ghouls[i];
      // Predatory prowling speed modulation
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
      const prev = evalGhoulPos(g, theta - eps);
      const curr = evalGhoulPos(g, theta);
      const next = evalGhoulPos(g, theta + eps);

      const dx = next.x - curr.x;
      const dz = next.z - curr.z;
      const heading = Math.atan2(dx, dz);
      const prevHeading = Math.atan2(curr.x - prev.x, curr.z - prev.z);
      const turnRate = wrapAngle(heading - prevHeading) / 0.06;
      const bank = -Math.tanh(turnRate * 0.5) * 0.22;
      const turnLook = Math.tanh(turnRate * 0.5) * 0.24;

      // Periodic leap cycle: 65% low prowl, 35% parabolic leap arc
      const cycle = ((time * g.leapFreq + i * 0.5) % 1.0 + 1.0) % 1.0;
      let leapY = 0;
      let leapBlend = 0;
      let leapPitch = 0;
      let isLeaping = false;
      if (cycle > 0.65) {
        isLeaping = true;
        const lp = (cycle - 0.65) / 0.35;
        const arc = Math.sin(lp * Math.PI);
        leapY = arc * g.leapHeight;
        leapBlend = Math.pow(arc, 0.55);
        // Smooth nose-up on takeoff, level at apex, nose-down into landing
        leapPitch = -Math.cos(lp * Math.PI) * 0.26 * arc;
      }

      const py = getY(curr.x, curr.z) + leapY;
      g.root.position.set(curr.x, py, curr.z);
      g.root.rotation.y = heading;

      // Terrain slope pitch + parabolic leap pitch & smooth turn banking
      const stepLen = Math.hypot(dx, dz) || 1;
      const fx = dx / stepLen;
      const fz = dz / stepLen;
      const hFront = getY(curr.x + fx * 0.7, curr.z + fz * 0.7);
      const hBack = getY(curr.x - fx * 0.7, curr.z - fz * 0.7);
      const slopePitch = clamp(-Math.atan2(hFront - hBack, 1.4) * 0.55, -0.26, 0.26);
      g.root.rotation.x = slopePitch * (1 - leapBlend) + leapPitch;
      g.root.rotation.z = bank;

      // Stalking crouched prowl smoothly blended with mid-air pounce pose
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

      // Predatory head tracking, pitch & gentle feral sway
      g.headPivot.rotation.y = turnLook * 0.8 + Math.sin(time * 2.1 + i * 2.7) * 0.15;
      g.headPivot.rotation.x = -0.38 - leapBlend * 0.2 + Math.sin(prowl * 2.0) * 0.045 * (1 - leapBlend);
      g.headPivot.rotation.z = -bank * 0.4 + Math.sin(time * 1.9 + i * 1.8) * 0.06;

      // Emissive radioactive spine pulse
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

      // Smooth fade in and fade out
      const fadeIn = Math.min(1, life / 0.2);
      const fadeOut = Math.max(0, 1 - Math.max(0, life - 0.55) / 0.45);
      v.mat.opacity = 0.34 * fadeIn * fadeOut;
    }

    // --- Animate Flickering Yellow Hazard Beacon ---
    beaconRotor.rotation.y = time * 3.4;

    // Electrical sputter flicker combined with steady rotation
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
