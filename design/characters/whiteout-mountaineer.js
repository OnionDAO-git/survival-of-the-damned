// Dr. Soren Halvorsen — Whiteout Mountaineer (Polar Expeditionist)
// Stylized low-poly Three.js character model (RuneScape & Magicka 2 inspired)
// Contract: zero imports, export createCharacter(THREE) -> { group, update(t) }

export function createCharacter(THREE) {
  const group = new THREE.Group();
  group.name = 'WhiteoutMountaineer_DrSorenHalvorsen';

  // Helper: MeshStandardMaterial with flatShading enforced
  function makeMat(opts) {
    return new THREE.MeshStandardMaterial({
      roughness: 0.78,
      metalness: 0.08,
      ...opts,
      flatShading: true,
    });
  }

  // Helper: Mesh with castShadow & receiveShadow enforced
  function makeMesh(geometry, material, pos, rot, scale) {
    const mesh = new THREE.Mesh(geometry, material);
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    if (pos) mesh.position.set(pos[0], pos[1], pos[2]);
    if (rot) mesh.rotation.set(rot[0], rot[1], rot[2]);
    if (scale) mesh.scale.set(scale[0], scale[1], scale[2]);
    return mesh;
  }

  // ---------------------------------------------------------------------------
  // Palette & Materials
  // ---------------------------------------------------------------------------
  const matParkaOrange = makeMat({ color: 0xea580c, roughness: 0.72, metalness: 0.05 });
  const matParkaOrangeDark = makeMat({ color: 0xc2410c, roughness: 0.78, metalness: 0.05 });
  const matFrostWhite = makeMat({ color: 0xf1f5f9, roughness: 0.7, metalness: 0.05 });
  const matFurTrim = makeMat({ color: 0xe2e8f0, roughness: 0.92, metalness: 0.0 });
  const matFurShadow = makeMat({ color: 0xcbd5e1, roughness: 0.95, metalness: 0.0 });
  const matAlpinePants = makeMat({ color: 0x1e293b, roughness: 0.82, metalness: 0.08 });
  const matCharcoal = makeMat({ color: 0x334155, roughness: 0.75, metalness: 0.15 });
  const matBootRubber = makeMat({ color: 0x0f172a, roughness: 0.88, metalness: 0.1 });
  const matBootUpper = makeMat({ color: 0x273449, roughness: 0.76, metalness: 0.12 });
  const matHarness = makeMat({ color: 0x1f2937, roughness: 0.8, metalness: 0.1 });
  const matHarnessAccent = makeMat({ color: 0xf59e0b, roughness: 0.6, metalness: 0.15 });
  const matSteel = makeMat({ color: 0xcbd5e1, roughness: 0.28, metalness: 0.82 });
  const matSteelDark = makeMat({ color: 0x475569, roughness: 0.38, metalness: 0.72 });
  const matSkin = makeMat({ color: 0xe6b89c, roughness: 0.72, metalness: 0.02 });
  const matCheek = makeMat({ color: 0xd98a7c, roughness: 0.78, metalness: 0.02 });
  const matBeard = makeMat({ color: 0x6b4f35, roughness: 0.9, metalness: 0.0 });
  const matBeanie = makeMat({ color: 0x1e3a5f, roughness: 0.88, metalness: 0.02 });
  const matBeanieCuff = makeMat({ color: 0x172554, roughness: 0.9, metalness: 0.02 });
  const matEyes = makeMat({ color: 0x0f172a, roughness: 0.3, metalness: 0.1 });
  const matGoggleFrame = makeMat({ color: 0x1e293b, roughness: 0.5, metalness: 0.3 });
  const matGoggleLens = makeMat({
    color: 0x93c5fd,
    emissive: 0x93c5fd,
    emissiveIntensity: 0.95,
    roughness: 0.18,
    metalness: 0.25,
  });
  const matBeacon = makeMat({
    color: 0x93c5fd,
    emissive: 0x38bdf8,
    emissiveIntensity: 1.2,
    roughness: 0.2,
    metalness: 0.2,
  });
  const matCryoRing = makeMat({
    color: 0x93c5fd,
    emissive: 0x60a5fa,
    emissiveIntensity: 1.15,
    roughness: 0.2,
    metalness: 0.15,
    transparent: true,
    opacity: 0.88,
  });
  const matCryoGlyph = makeMat({
    color: 0xbfdbfe,
    emissive: 0x93c5fd,
    emissiveIntensity: 1.0,
    roughness: 0.22,
    metalness: 0.15,
    transparent: true,
    opacity: 0.82,
  });
  const matFrostShard = makeMat({
    color: 0xbae6fd,
    emissive: 0x60a5fa,
    emissiveIntensity: 0.85,
    roughness: 0.15,
    metalness: 0.25,
    transparent: true,
    opacity: 0.88,
  });

  // ---------------------------------------------------------------------------
  // Lower Body: Insulated Snow Boots, Dark Alpine Pants, Climbing Harness
  // Feet rest cleanly at y = 0.0
  // ---------------------------------------------------------------------------
  const lowerBody = new THREE.Group();
  group.add(lowerBody);

  [-1, 1].forEach((side) => {
    const legX = side * 0.185;
    const legGroup = new THREE.Group();
    legGroup.position.set(legX, 0, 0);
    lowerBody.add(legGroup);

    // Heavy treaded snow boot sole — bottom cleanly at y = 0.0
    legGroup.add(makeMesh(new THREE.BoxGeometry(0.24, 0.07, 0.38), matBootRubber, [0, 0.035, 0.045]));
    // Front & rear crampon steel plates (flush above y = 0.01)
    legGroup.add(makeMesh(new THREE.BoxGeometry(0.25, 0.025, 0.07), matSteelDark, [0, 0.025, 0.18]));
    legGroup.add(makeMesh(new THREE.BoxGeometry(0.25, 0.025, 0.07), matSteelDark, [0, 0.025, -0.09]));

    // Insulated boot upper shell
    legGroup.add(makeMesh(new THREE.BoxGeometry(0.22, 0.16, 0.33), matBootUpper, [0, 0.145, 0.03]));
    // Reinforced toe cap
    legGroup.add(makeMesh(new THREE.BoxGeometry(0.21, 0.11, 0.11), matBootRubber, [0, 0.115, 0.185]));
    // Orange thermal boot strap & front buckle
    legGroup.add(makeMesh(new THREE.BoxGeometry(0.23, 0.035, 0.16), matParkaOrange, [0, 0.175, 0.07]));
    legGroup.add(makeMesh(new THREE.BoxGeometry(0.08, 0.04, 0.03), matSteel, [0, 0.18, 0.155]));
    // Frost-white snow gaiter cuff
    legGroup.add(makeMesh(new THREE.CylinderGeometry(0.125, 0.13, 0.07, 7), matFrostWhite, [0, 0.255, 0.0]));

    // Dark alpine pants — lower leg (shin)
    legGroup.add(makeMesh(new THREE.CylinderGeometry(0.12, 0.11, 0.32, 7), matAlpinePants, [0, 0.43, 0.0]));
    // Reinforced articulated knee pad
    legGroup.add(makeMesh(new THREE.BoxGeometry(0.16, 0.13, 0.09), matCharcoal, [0, 0.56, 0.095]));
    legGroup.add(makeMesh(new THREE.BoxGeometry(0.12, 0.025, 0.02), matParkaOrange, [0, 0.56, 0.14]));

    // Dark alpine pants — upper thigh
    legGroup.add(makeMesh(new THREE.CylinderGeometry(0.145, 0.125, 0.30, 7), matAlpinePants, [0, 0.72, 0.0]));

    // Climbing harness thigh loop
    legGroup.add(makeMesh(new THREE.CylinderGeometry(0.152, 0.148, 0.055, 7), matHarness, [0, 0.74, 0.0]));
    legGroup.add(makeMesh(new THREE.BoxGeometry(0.04, 0.06, 0.05), matHarnessAccent, [side * 0.14, 0.74, 0.04]));
  });

  // Pelvis / Hips block
  lowerBody.add(makeMesh(new THREE.BoxGeometry(0.56, 0.20, 0.35), matAlpinePants, [0, 0.87, 0.0]));

  // Climbing harness waist belt & hardware
  lowerBody.add(makeMesh(new THREE.BoxGeometry(0.60, 0.08, 0.39), matHarness, [0, 0.91, 0.0]));
  lowerBody.add(makeMesh(new THREE.BoxGeometry(0.61, 0.022, 0.40), matHarnessAccent, [0, 0.91, 0.0]));
  // Front belay loop & steel buckle
  lowerBody.add(makeMesh(new THREE.BoxGeometry(0.10, 0.095, 0.05), matSteel, [0, 0.91, 0.205]));
  lowerBody.add(makeMesh(new THREE.BoxGeometry(0.06, 0.11, 0.04), matParkaOrange, [0, 0.86, 0.21]));
  // Side carabiners & gear loops
  lowerBody.add(makeMesh(new THREE.TorusGeometry(0.045, 0.012, 5, 8), matSteel, [-0.31, 0.86, 0.04], [0, Math.PI / 2, 0]));
  lowerBody.add(makeMesh(new THREE.TorusGeometry(0.045, 0.012, 5, 8), matBeacon, [-0.31, 0.85, -0.05], [0, Math.PI / 2, 0]));
  // Left-hip insulated tool / chalk pouch
  lowerBody.add(makeMesh(new THREE.BoxGeometry(0.11, 0.14, 0.13), matCharcoal, [0.33, 0.86, 0.02]));
  lowerBody.add(makeMesh(new THREE.BoxGeometry(0.115, 0.04, 0.135), matFrostWhite, [0.33, 0.91, 0.02]));

  // ---------------------------------------------------------------------------
  // Upper Body Group (pivots at y = 0.92 for idle breathing)
  // ---------------------------------------------------------------------------
  const upperBody = new THREE.Group();
  upperBody.position.set(0, 0.92, 0);
  group.add(upperBody);

  // Heavy Expedition Parka — lower skirt & hem flaring over harness
  upperBody.add(makeMesh(new THREE.CylinderGeometry(0.32, 0.35, 0.16, 8), matParkaOrange, [0, 0.06, 0], null, [1.08, 1.0, 0.78]));
  upperBody.add(makeMesh(new THREE.CylinderGeometry(0.348, 0.355, 0.05, 8), matFrostWhite, [0, -0.01, 0], null, [1.08, 1.0, 0.78]));

  // Main chunky heroic torso (burnt-orange expedition parka)
  upperBody.add(makeMesh(new THREE.CylinderGeometry(0.38, 0.31, 0.50, 8), matParkaOrange, [0, 0.36, 0], null, [1.1, 1.0, 0.78]));

  // Frost-white expedition upper yoke & shoulder mantle
  upperBody.add(makeMesh(new THREE.BoxGeometry(0.76, 0.17, 0.52), matFrostWhite, [0, 0.54, 0.0]));
  // Front & back orange center chest panels breaking up the yoke cleanly
  upperBody.add(makeMesh(new THREE.BoxGeometry(0.28, 0.16, 0.06), matParkaOrangeDark, [0, 0.51, 0.255]));
  // Storm-flap central zipper placket
  upperBody.add(makeMesh(new THREE.BoxGeometry(0.09, 0.62, 0.05), matCharcoal, [0, 0.30, 0.275]));
  // Snap buttons down placket
  for (let i = 0; i < 4; i++) {
    upperBody.add(makeMesh(new THREE.BoxGeometry(0.03, 0.03, 0.025), matSteel, [0, 0.08 + i * 0.14, 0.305]));
  }

  // Heavy parka bellows pockets (front left & right)
  [-1, 1].forEach((side) => {
    upperBody.add(makeMesh(new THREE.BoxGeometry(0.18, 0.16, 0.07), matParkaOrangeDark, [side * 0.20, 0.14, 0.27]));
    upperBody.add(makeMesh(new THREE.BoxGeometry(0.19, 0.04, 0.075), matFrostWhite, [side * 0.20, 0.21, 0.275]));
  });

  // Climbing harness chest straps & cryo-beacon badge
  [-1, 1].forEach((side) => {
    upperBody.add(makeMesh(new THREE.BoxGeometry(0.065, 0.58, 0.04), matHarness, [side * 0.18, 0.33, 0.275]));
  });
  // Horizontal chest sternum strap with steel clip
  upperBody.add(makeMesh(new THREE.BoxGeometry(0.42, 0.055, 0.045), matHarness, [0, 0.39, 0.285]));
  upperBody.add(makeMesh(new THREE.BoxGeometry(0.08, 0.07, 0.055), matSteel, [0, 0.39, 0.295]));
  // Glowing cryo-sensor badge on left chest (+X)
  upperBody.add(makeMesh(new THREE.BoxGeometry(0.09, 0.08, 0.04), matCharcoal, [0.22, 0.45, 0.285]));
  const chestBeaconMesh = makeMesh(new THREE.BoxGeometry(0.055, 0.04, 0.02), matBeacon, [0.22, 0.45, 0.305]);
  upperBody.add(chestBeaconMesh);

  // ---------------------------------------------------------------------------
  // Chunky Fur-Trimmed Hood Collar
  // ---------------------------------------------------------------------------
  const collarGroup = new THREE.Group();
  collarGroup.position.set(0, 0.65, 0.01);
  upperBody.add(collarGroup);

  // Folded parka hood resting behind the neck (-Z)
  collarGroup.add(makeMesh(new THREE.BoxGeometry(0.44, 0.18, 0.22), matParkaOrange, [0, 0.02, -0.17], [0.25, 0, 0]));
  collarGroup.add(makeMesh(new THREE.BoxGeometry(0.40, 0.10, 0.16), matParkaOrangeDark, [0, -0.04, -0.22], [0.35, 0, 0]));

  // Thick faceted fur ruff segments wrapping around collar
  const ruffCount = 10;
  for (let i = 0; i < ruffCount; i++) {
    const angle = (i / ruffCount) * Math.PI * 2;
    const rx = Math.sin(angle) * 0.25;
    const rz = Math.cos(angle) * 0.22 - 0.02;
    const mat = i % 2 === 0 ? matFurTrim : matFurShadow;
    const tuftRadius = i === 0 ? 0.075 : 0.105; // slightly lower at chin (+Z)
    const tuftY = i === 0 ? -0.02 : 0.04 + (rz < 0 ? 0.03 : 0);
    collarGroup.add(
      makeMesh(
        new THREE.DodecahedronGeometry(tuftRadius, 0),
        mat,
        [rx, tuftY, rz],
        [i * 0.5, angle, i * 0.3],
        [1.15, 0.9, 1.05]
      )
    );
  }

  // ---------------------------------------------------------------------------
  // Head, Frost-Dusted Beard, Knit Beanie & Glowing Snow Goggles
  // Pivot at upperBody y = 0.72 (world y = 1.64)
  // ---------------------------------------------------------------------------
  const headGroup = new THREE.Group();
  headGroup.position.set(0, 0.72, 0.02);
  upperBody.add(headGroup);

  // Neck
  headGroup.add(makeMesh(new THREE.CylinderGeometry(0.11, 0.13, 0.12, 7), matSkin, [0, 0.02, 0]));

  // Chunky low-poly heroic head (world y ~ 1.81)
  headGroup.add(makeMesh(new THREE.BoxGeometry(0.32, 0.33, 0.31), matSkin, [0, 0.18, 0.0]));
  // Brow ridge
  headGroup.add(makeMesh(new THREE.BoxGeometry(0.30, 0.05, 0.06), matSkin, [0, 0.24, 0.15]));
  // Nose
  headGroup.add(makeMesh(new THREE.BoxGeometry(0.065, 0.075, 0.075), matSkin, [0, 0.17, 0.175]));
  // Cold-flushed cheeks
  headGroup.add(makeMesh(new THREE.BoxGeometry(0.07, 0.045, 0.02), matCheek, [-0.095, 0.145, 0.155]));
  headGroup.add(makeMesh(new THREE.BoxGeometry(0.07, 0.045, 0.02), matCheek, [0.095, 0.145, 0.155]));
  // Ears
  headGroup.add(makeMesh(new THREE.BoxGeometry(0.05, 0.09, 0.07), matSkin, [-0.175, 0.18, -0.01]));
  headGroup.add(makeMesh(new THREE.BoxGeometry(0.05, 0.09, 0.07), matSkin, [0.175, 0.18, -0.01]));

  // Determined eyes & bushy brows
  [-1, 1].forEach((side) => {
    headGroup.add(makeMesh(new THREE.BoxGeometry(0.045, 0.04, 0.025), matEyes, [side * 0.075, 0.20, 0.155]));
    headGroup.add(makeMesh(new THREE.BoxGeometry(0.08, 0.03, 0.035), matBeard, [side * 0.075, 0.238, 0.162], [0, 0, side * -0.08]));
  });

  // Rugged Nordic beard & mustache with frost-white tips
  headGroup.add(makeMesh(new THREE.BoxGeometry(0.28, 0.12, 0.14), matBeard, [0, 0.07, 0.12]));
  headGroup.add(makeMesh(new THREE.BoxGeometry(0.22, 0.09, 0.12), matBeard, [0, 0.01, 0.135]));
  headGroup.add(makeMesh(new THREE.BoxGeometry(0.18, 0.045, 0.06), matBeard, [0, 0.115, 0.168]));
  // Frost dusting on lower beard
  headGroup.add(makeMesh(new THREE.BoxGeometry(0.16, 0.045, 0.08), matFrostWhite, [0, -0.02, 0.15]));
  headGroup.add(makeMesh(new THREE.BoxGeometry(0.07, 0.03, 0.03), matFrostWhite, [-0.07, 0.105, 0.19]));
  headGroup.add(makeMesh(new THREE.BoxGeometry(0.07, 0.03, 0.03), matFrostWhite, [0.07, 0.105, 0.19]));

  // Knit Beanie (top of pom-pom reaches world y ~ 2.20)
  // Folded cuff
  headGroup.add(makeMesh(new THREE.CylinderGeometry(0.20, 0.205, 0.10, 8), matBeanieCuff, [0, 0.33, -0.005], null, [1.02, 1.0, 1.02]));
  // Main knitted dome
  headGroup.add(makeMesh(new THREE.CylinderGeometry(0.155, 0.195, 0.13, 8), matBeanie, [0, 0.43, -0.01]));
  // Frost-white Nordic band stripe on beanie
  headGroup.add(makeMesh(new THREE.CylinderGeometry(0.178, 0.188, 0.038, 8), matFrostWhite, [0, 0.40, -0.008]));
  // Orange accent stripe
  headGroup.add(makeMesh(new THREE.CylinderGeometry(0.162, 0.172, 0.025, 8), matParkaOrange, [0, 0.435, -0.01]));
  // Top cap & chunky pom-pom (world y = 1.64 + 0.525 + 0.055 = 2.22)
  headGroup.add(makeMesh(new THREE.DodecahedronGeometry(0.068, 0), matFrostWhite, [0, 0.52, -0.015]));

  // Glowing Ice-Blue Snow Goggles pushed up on forehead
  const gogglesGroup = new THREE.Group();
  gogglesGroup.position.set(0, 0.32, 0.175);
  gogglesGroup.rotation.x = -0.18;
  headGroup.add(gogglesGroup);

  // Elastic goggle strap wrapping around beanie cuff
  headGroup.add(makeMesh(new THREE.CylinderGeometry(0.208, 0.21, 0.048, 8), matCharcoal, [0, 0.325, -0.005], null, [1.02, 1.0, 1.02]));
  // Chunky goggle housing
  gogglesGroup.add(makeMesh(new THREE.BoxGeometry(0.32, 0.115, 0.08), matGoggleFrame, [0, 0, 0]));
  // Twin glowing ice-blue lenses (#93c5fd)
  gogglesGroup.add(makeMesh(new THREE.BoxGeometry(0.12, 0.08, 0.04), matGoggleLens, [-0.075, 0, 0.032], [0, -0.12, 0]));
  gogglesGroup.add(makeMesh(new THREE.BoxGeometry(0.12, 0.08, 0.04), matGoggleLens, [0.075, 0, 0.032], [0, 0.12, 0]));
  // Center bridge & metal frame rivets
  gogglesGroup.add(makeMesh(new THREE.BoxGeometry(0.035, 0.075, 0.055), matSteelDark, [0, 0, 0.03]));
  gogglesGroup.add(makeMesh(new THREE.BoxGeometry(0.03, 0.04, 0.03), matParkaOrange, [-0.16, 0, 0.0]));
  gogglesGroup.add(makeMesh(new THREE.BoxGeometry(0.03, 0.04, 0.03), matParkaOrange, [0.16, 0, 0.0]));

  // ---------------------------------------------------------------------------
  // Bulky Comms / Heater Backpack with Antenna (attached to upperBody, -Z)
  // ---------------------------------------------------------------------------
  const backpackGroup = new THREE.Group();
  backpackGroup.position.set(0, 0.34, -0.34);
  upperBody.add(backpackGroup);

  // Main insulated pack body
  backpackGroup.add(makeMesh(new THREE.BoxGeometry(0.46, 0.54, 0.28), matCharcoal, [0, 0, 0]));
  // Frost-white armored shell plates
  backpackGroup.add(makeMesh(new THREE.BoxGeometry(0.42, 0.36, 0.05), matFrostWhite, [0, -0.02, -0.14]));
  // Burnt-orange storm flap lid
  backpackGroup.add(makeMesh(new THREE.BoxGeometry(0.48, 0.13, 0.30), matParkaOrange, [0, 0.24, 0.0]));
  // Dual lid straps
  [-0.13, 0.13].forEach((sx) => {
    backpackGroup.add(makeMesh(new THREE.BoxGeometry(0.05, 0.30, 0.04), matHarness, [sx, 0.10, -0.155]));
    backpackGroup.add(makeMesh(new THREE.BoxGeometry(0.055, 0.04, 0.045), matSteel, [sx, 0.02, -0.165]));
  });

  // Heater exhaust grill & thermal core vents on back
  backpackGroup.add(makeMesh(new THREE.BoxGeometry(0.28, 0.14, 0.06), matSteelDark, [0, -0.14, -0.155]));
  for (let i = 0; i < 3; i++) {
    backpackGroup.add(makeMesh(new THREE.BoxGeometry(0.22, 0.02, 0.02), matParkaOrange, [0, -0.10 - i * 0.04, -0.185]));
  }

  // Side cryo-coolant / fuel canister (right side of pack, -X)
  backpackGroup.add(makeMesh(new THREE.CylinderGeometry(0.065, 0.065, 0.30, 7), matSteel, [-0.27, -0.02, -0.02]));
  backpackGroup.add(makeMesh(new THREE.CylinderGeometry(0.068, 0.068, 0.09, 7), matBeacon, [-0.27, 0.02, -0.02]));
  backpackGroup.add(makeMesh(new THREE.CylinderGeometry(0.072, 0.072, 0.04, 7), matCharcoal, [-0.27, 0.13, -0.02]));

  // Rolled thermal bedroll strapped beneath pack
  backpackGroup.add(
    makeMesh(new THREE.CylinderGeometry(0.085, 0.085, 0.48, 8), matParkaOrangeDark, [0, -0.32, -0.01], [0, 0, Math.PI / 2])
  );
  [-0.14, 0.14].forEach((sx) => {
    backpackGroup.add(
      makeMesh(new THREE.CylinderGeometry(0.092, 0.092, 0.04, 8), matHarness, [sx, -0.32, -0.01], [0, 0, Math.PI / 2])
    );
  });

  // Comms radio module & tall whip antenna (left-back side, +X)
  backpackGroup.add(makeMesh(new THREE.BoxGeometry(0.11, 0.24, 0.14), matSteelDark, [0.26, 0.14, -0.04]));
  backpackGroup.add(makeMesh(new THREE.CylinderGeometry(0.032, 0.042, 0.09, 6), matCharcoal, [0.26, 0.30, -0.04]));
  // Whip antenna mast
  backpackGroup.add(makeMesh(new THREE.CylinderGeometry(0.012, 0.02, 0.62, 6), matSteel, [0.26, 0.63, -0.04]));
  // Glowing cryo-comms beacon tip
  const antennaTipMesh = makeMesh(new THREE.OctahedronGeometry(0.035, 0), matBeacon, [0.26, 0.96, -0.04]);
  backpackGroup.add(antennaTipMesh);

  // ---------------------------------------------------------------------------
  // Left Arm (at +X, balanced expedition stance)
  // ---------------------------------------------------------------------------
  const leftArm = new THREE.Group();
  leftArm.position.set(0.45, 0.54, 0.02);
  leftArm.rotation.set(0.14, 0, 0.14);
  upperBody.add(leftArm);

  // Padded frost-white & orange shoulder pauldron
  leftArm.add(makeMesh(new THREE.DodecahedronGeometry(0.155, 0), matFrostWhite, [0.01, 0.02, 0], null, [1.0, 0.95, 1.0]));
  // Upper arm sleeve
  leftArm.add(makeMesh(new THREE.CylinderGeometry(0.115, 0.105, 0.28, 7), matParkaOrange, [0.02, -0.15, 0]));
  // Elbow patch
  leftArm.add(makeMesh(new THREE.BoxGeometry(0.13, 0.10, 0.14), matCharcoal, [0.03, -0.28, -0.01]));
  // Forearm angled slightly forward
  const leftForearm = new THREE.Group();
  leftForearm.position.set(0.02, -0.29, 0.0);
  leftForearm.rotation.x = -0.35;
  leftArm.add(leftForearm);

  leftForearm.add(makeMesh(new THREE.CylinderGeometry(0.10, 0.095, 0.24, 7), matParkaOrange, [0, -0.11, 0]));
  leftForearm.add(makeMesh(new THREE.CylinderGeometry(0.105, 0.105, 0.05, 7), matFrostWhite, [0, -0.21, 0]));
  // Heavy insulated glove
  leftForearm.add(makeMesh(new THREE.BoxGeometry(0.14, 0.14, 0.15), matBootRubber, [0, -0.29, 0.01]));
  leftForearm.add(makeMesh(new THREE.BoxGeometry(0.06, 0.08, 0.07), matCharcoal, [-0.07, -0.28, 0.04]));

  // ---------------------------------------------------------------------------
  // Right Arm (-X when facing +Z) + Steel Ice Axe
  // ---------------------------------------------------------------------------
  const rightArm = new THREE.Group();
  rightArm.position.set(-0.45, 0.54, 0.02);
  rightArm.rotation.set(-0.48, 0, -0.14);
  upperBody.add(rightArm);

  // Padded shoulder pauldron
  rightArm.add(makeMesh(new THREE.DodecahedronGeometry(0.155, 0), matFrostWhite, [-0.01, 0.02, 0], null, [1.0, 0.95, 1.0]));
  // Upper arm sleeve
  rightArm.add(makeMesh(new THREE.CylinderGeometry(0.115, 0.105, 0.28, 7), matParkaOrange, [-0.02, -0.15, 0]));
  // Elbow pad
  rightArm.add(makeMesh(new THREE.BoxGeometry(0.13, 0.10, 0.14), matCharcoal, [-0.03, -0.28, -0.01]));

  const rightForearm = new THREE.Group();
  rightForearm.position.set(-0.02, -0.29, 0.0);
  rightForearm.rotation.x = -0.55;
  rightArm.add(rightForearm);

  rightForearm.add(makeMesh(new THREE.CylinderGeometry(0.10, 0.095, 0.24, 7), matParkaOrange, [0, -0.11, 0]));
  rightForearm.add(makeMesh(new THREE.CylinderGeometry(0.105, 0.105, 0.05, 7), matFrostWhite, [0, -0.21, 0]));
  // Heavy insulated glove gripping the ice axe
  rightForearm.add(makeMesh(new THREE.BoxGeometry(0.14, 0.14, 0.15), matBootRubber, [0, -0.29, 0.01]));
  rightForearm.add(makeMesh(new THREE.BoxGeometry(0.06, 0.08, 0.07), matCharcoal, [0.07, -0.28, 0.04]));

  // Steel Ice Axe held in right hand
  const iceAxeGroup = new THREE.Group();
  iceAxeGroup.position.set(0, -0.30, 0.04);
  iceAxeGroup.rotation.set(Math.PI / 2 - 0.15, 0.08, 0);
  rightForearm.add(iceAxeGroup);

  // Anodized shaft
  iceAxeGroup.add(makeMesh(new THREE.CylinderGeometry(0.022, 0.024, 0.92, 6), matSteelDark, [0, 0.20, 0]));
  // Grip wrap around hand
  iceAxeGroup.add(makeMesh(new THREE.CylinderGeometry(0.028, 0.028, 0.22, 6), matParkaOrange, [0, -0.02, 0]));
  // Bottom steel spike ferrule
  iceAxeGroup.add(makeMesh(new THREE.ConeGeometry(0.025, 0.12, 6), matSteel, [0, -0.31, 0], [Math.PI, 0, 0]));
  // Forged steel head collar
  iceAxeGroup.add(makeMesh(new THREE.BoxGeometry(0.065, 0.085, 0.12), matSteel, [0, 0.65, 0]));
  // Curved serrated steel pick pointing forward (+Z in axe local space -> upward/forward in world)
  iceAxeGroup.add(makeMesh(new THREE.BoxGeometry(0.026, 0.055, 0.24), matSteel, [0, 0.64, 0.15], [0.22, 0, 0]));
  iceAxeGroup.add(makeMesh(new THREE.ConeGeometry(0.024, 0.12, 4), matSteel, [0, 0.60, 0.29], [Math.PI / 2 + 0.35, 0, 0]));
  // Adze blade pointing opposite (-Z)
  iceAxeGroup.add(makeMesh(new THREE.BoxGeometry(0.09, 0.024, 0.14), matSteel, [0, 0.66, -0.11], [-0.15, 0, 0]));

  // ---------------------------------------------------------------------------
  // Magicka 2-Style Cryo VFX:
  // 1) Glowing ice-blue cryo-shield ring at y = 0.04
  // 2) 6 orbiting crystalline frost shards
  // ---------------------------------------------------------------------------
  const cryoRingGroup = new THREE.Group();
  cryoRingGroup.position.set(0, 0.04, 0);
  group.add(cryoRingGroup);

  // Main glowing cryo-shield ring
  cryoRingGroup.add(makeMesh(new THREE.TorusGeometry(0.78, 0.026, 6, 24), matCryoRing, [0, 0, 0], [Math.PI / 2, 0, 0]));
  // Outer faint crystalline rim
  cryoRingGroup.add(makeMesh(new THREE.TorusGeometry(0.90, 0.012, 5, 24), matCryoGlyph, [0, -0.005, 0], [Math.PI / 2, 0, 0]));

  // 6 radial frost-chevron markers on outer ring
  for (let i = 0; i < 6; i++) {
    const a = (i / 6) * Math.PI * 2;
    cryoRingGroup.add(
      makeMesh(
        new THREE.BoxGeometry(0.05, 0.016, 0.14),
        matCryoGlyph,
        [Math.sin(a) * 0.84, 0.004, Math.cos(a) * 0.84],
        [0, a, 0]
      )
    );
  }

  // Counter-rotating inner rune ring
  const cryoInnerRingGroup = new THREE.Group();
  cryoInnerRingGroup.position.set(0, 0.042, 0);
  group.add(cryoInnerRingGroup);

  const glyphCount = 8;
  for (let i = 0; i < glyphCount; i++) {
    const a = (i / glyphCount) * Math.PI * 2;
    cryoInnerRingGroup.add(
      makeMesh(
        new THREE.OctahedronGeometry(0.048, 0),
        matCryoGlyph,
        [Math.sin(a) * 0.64, 0, Math.cos(a) * 0.64],
        [0, a + Math.PI / 4, 0],
        [1.1, 0.22, 1.1]
      )
    );
  }

  // 6 Orbiting Crystalline Frost Shards
  const shardOrbitGroup = new THREE.Group();
  shardOrbitGroup.position.set(0, 0.98, 0);
  group.add(shardOrbitGroup);

  const frostShards = [];
  const shardCount = 6;
  for (let i = 0; i < shardCount; i++) {
    const angle = (i / shardCount) * Math.PI * 2;
    const radius = 0.92 + (i % 2) * 0.08;
    const baseY = ((i % 3) - 1) * 0.26;
    const baseTiltX = (i % 2 === 0 ? 1 : -1) * 0.22;

    const shardPivot = new THREE.Group();
    shardPivot.position.set(Math.sin(angle) * radius, baseY, Math.cos(angle) * radius);
    shardPivot.rotation.set(baseTiltX, angle, 0.18);

    // Main elongated frost crystal
    shardPivot.add(
      makeMesh(new THREE.OctahedronGeometry(0.095, 0), matFrostShard, [0, 0, 0], null, [0.58, 1.85, 0.58])
    );
    // Secondary angled crystal spur
    shardPivot.add(
      makeMesh(new THREE.OctahedronGeometry(0.055, 0), matCryoGlyph, [0.04, -0.05, 0.02], [0.2, 0.4, -0.45], [0.55, 1.35, 0.55])
    );

    shardOrbitGroup.add(shardPivot);
    frostShards.push({
      node: shardPivot,
      baseY,
      baseTiltX,
      phase: i * ((Math.PI * 2) / shardCount),
    });
  }

  // ---------------------------------------------------------------------------
  // Animation Loop: update(t)
  // ---------------------------------------------------------------------------
  function update(t) {
    const time = typeof t === 'number' && Number.isFinite(t) ? t : 0;

    // Idle breathing (torso lift & gentle pitch)
    const breath = Math.sin(time * 2.1);
    upperBody.position.y = 0.92 + breath * 0.018;
    upperBody.rotation.x = Math.sin(time * 2.1 - 0.4) * 0.018;

    // Subtle head scan & breathing nod
    headGroup.rotation.y = Math.sin(time * 0.7) * 0.07;
    headGroup.rotation.x = breath * 0.022;

    // Gentle ice-axe arm sway & left-arm counterbalance
    rightArm.rotation.x = -0.48 + Math.sin(time * 1.55) * 0.075;
    rightArm.rotation.z = -0.14 + Math.cos(time * 1.55) * 0.035;
    leftArm.rotation.x = 0.14 - Math.sin(time * 1.55) * 0.045;
    leftArm.rotation.z = 0.14 + breath * 0.02;

    // Rotating cryo-shield ring & counter-rotating inner rune ring
    cryoRingGroup.rotation.y = time * 0.55;
    cryoInnerRingGroup.rotation.y = -time * 0.85;
    matCryoRing.emissiveIntensity = 1.05 + Math.sin(time * 3.0) * 0.25;

    // Orbiting crystalline frost shards
    shardOrbitGroup.rotation.y = time * 0.85;
    for (let i = 0; i < frostShards.length; i++) {
      const s = frostShards[i];
      s.node.position.y = s.baseY + Math.sin(time * 2.4 + s.phase) * 0.11;
      s.node.rotation.y = time * 1.7 + s.phase;
      s.node.rotation.x = s.baseTiltX + Math.sin(time * 1.5 + s.phase) * 0.12;
    }

    // Subtle cryo-comms beacon pulse
    const pulse = 0.9 + Math.sin(time * 4.2) * 0.35;
    matBeacon.emissiveIntensity = pulse;
    antennaTipMesh.rotation.y = time * 2.0;
    chestBeaconMesh.scale.setScalar(1.0);
  }

  return { group, update };
}
