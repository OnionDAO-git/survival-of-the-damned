// Maren "Switch" Vance — Chicago Loop Transit Courier
// Stylized low-poly 3D character model (RuneScape & Magicka 2 chunky isometric proportions)

export function createCharacter(THREE) {
  const group = new THREE.Group();
  group.name = 'MarenSwitchVance';

  // Helper: guarantee MeshStandardMaterial with flatShading: true on every material
  function makeMat(opts) {
    return new THREE.MeshStandardMaterial({
      flatShading: true,
      roughness: 0.78,
      metalness: 0.1,
      ...opts,
    });
  }

  // Helper: guarantee castShadow & receiveShadow on every mesh
  function makeMesh(geo, mat, pos, rot, scale) {
    const mesh = new THREE.Mesh(geo, mat);
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    if (pos) mesh.position.set(pos[0], pos[1], pos[2]);
    if (rot) mesh.rotation.set(rot[0], rot[1], rot[2]);
    if (scale) mesh.scale.set(scale[0], scale[1], scale[2]);
    return mesh;
  }

  // --- Palette & Materials ---
  const matNavyJacket = makeMat({ color: 0x1e3a5f, roughness: 0.72, metalness: 0.12 });
  const matNavyDark = makeMat({ color: 0x142842, roughness: 0.8, metalness: 0.1 });
  const matUndershirt = makeMat({ color: 0x262c36, roughness: 0.85, metalness: 0.05 });
  const matCargoPants = makeMat({ color: 0x3a4048, roughness: 0.86, metalness: 0.05 });
  const matCargoPocket = makeMat({ color: 0x2f353d, roughness: 0.88, metalness: 0.05 });
  const matBootLeather = makeMat({ color: 0x251d1a, roughness: 0.82, metalness: 0.08 });
  const matBootSole = makeMat({ color: 0x161618, roughness: 0.92, metalness: 0.05 });
  const matGloveLeather = makeMat({ color: 0x4b3020, roughness: 0.76, metalness: 0.08 });
  const matBeltLeather = makeMat({ color: 0x332218, roughness: 0.78, metalness: 0.1 });
  const matPackCanvas = makeMat({ color: 0x2c3e50, roughness: 0.84, metalness: 0.06 });
  const matPackTrim = makeMat({ color: 0x1a2430, roughness: 0.8, metalness: 0.15 });
  const matMetal = makeMat({ color: 0x8b9bb0, roughness: 0.42, metalness: 0.65 });
  const matDarkMetal = makeMat({ color: 0x2b313b, roughness: 0.48, metalness: 0.55 });
  const matSkin = makeMat({ color: 0xd9a07b, roughness: 0.76, metalness: 0.02 });
  const matHair = makeMat({ color: 0x241914, roughness: 0.85, metalness: 0.04 });
  const matEyeWhite = makeMat({ color: 0xf1f5f9, roughness: 0.4, metalness: 0.0 });
  const matEyeDark = makeMat({ color: 0x111827, roughness: 0.3, metalness: 0.05 });
  const matHeadband = makeMat({ color: 0x1e293b, roughness: 0.75, metalness: 0.15 });

  // Glowing cyan reflective "L"-line stripes & headlamp lens
  const matCyanStripe = makeMat({
    color: 0x38bdf8,
    emissive: 0x38bdf8,
    emissiveIntensity: 0.85,
    roughness: 0.32,
    metalness: 0.25,
  });

  const matHeadlampLens = makeMat({
    color: 0xbae6fd,
    emissive: 0x38bdf8,
    emissiveIntensity: 1.8,
    roughness: 0.2,
    metalness: 0.1,
  });

  const matRadioLed = makeMat({
    color: 0x38bdf8,
    emissive: 0x38bdf8,
    emissiveIntensity: 1.4,
    roughness: 0.25,
    metalness: 0.1,
  });

  // Magicka 2-style VFX materials (MeshStandardMaterial + flatShading: true)
  const matRingMain = makeMat({
    color: 0x38bdf8,
    emissive: 0x38bdf8,
    emissiveIntensity: 1.3,
    roughness: 0.25,
    metalness: 0.1,
    transparent: true,
    opacity: 0.82,
  });

  const matRingAccent = makeMat({
    color: 0x7dd3fc,
    emissive: 0x38bdf8,
    emissiveIntensity: 1.6,
    roughness: 0.2,
    metalness: 0.1,
    transparent: true,
    opacity: 0.9,
  });

  const matSparkBase = makeMat({
    color: 0x7dd3fc,
    emissive: 0x38bdf8,
    emissiveIntensity: 1.6,
    roughness: 0.2,
    metalness: 0.15,
    transparent: true,
    opacity: 0.92,
  });

  // =========================================================================
  // 1. LOWER BODY (BOOTS, CARGO PANTS, PELVIS, BELT, HIP GEAR)
  // =========================================================================
  const lowerBody = new THREE.Group();
  group.add(lowerBody);

  function buildLeg(side) {
    // side: -1 = left, +1 = right
    // Pivot cleanly at the hip joint (y = 0.90) so stride/sprint rotations swing from the hip
    const hipY = 0.90;
    const leg = new THREE.Group();
    leg.name = side < 0 ? 'leftLeg' : 'rightLeg';
    leg.position.set(side * 0.19, hipY, 0);
    leg.rotation.y = side * -0.07; // slight heroic outward toe stance
    leg.userData.restPos = { x: side * 0.19, y: hipY, z: 0 };
    leg.userData.restRot = { x: 0, y: side * -0.07, z: 0 };

    const legContent = new THREE.Group();
    legContent.position.set(0, -hipY, 0);
    leg.add(legContent);

    // Chunky boot sole — bottom rests cleanly at y = 0.00
    legContent.add(makeMesh(
      new THREE.BoxGeometry(0.21, 0.07, 0.34),
      matBootSole,
      [0, 0.035, 0.04]
    ));

    // Toe bumper tread
    legContent.add(makeMesh(
      new THREE.BoxGeometry(0.19, 0.05, 0.08),
      matBootSole,
      [0, 0.075, 0.18]
    ));

    // Boot upper foot
    legContent.add(makeMesh(
      new THREE.BoxGeometry(0.19, 0.14, 0.29),
      matBootLeather,
      [0, 0.14, 0.03]
    ));

    // Boot ankle shaft & collar
    legContent.add(makeMesh(
      new THREE.CylinderGeometry(0.105, 0.115, 0.20, 6),
      matBootLeather,
      [0, 0.28, -0.01]
    ));

    // Boot strap buckle
    legContent.add(makeMesh(
      new THREE.BoxGeometry(0.205, 0.035, 0.205),
      matDarkMetal,
      [0, 0.29, -0.01]
    ));

    // Cargo pant lower leg (chunky flared calf)
    legContent.add(makeMesh(
      new THREE.CylinderGeometry(0.125, 0.135, 0.28, 6),
      matCargoPants,
      [0, 0.49, -0.01]
    ));

    // Knee pad (dark protective guard)
    legContent.add(makeMesh(
      new THREE.BoxGeometry(0.15, 0.12, 0.07),
      matNavyDark,
      [0, 0.62, 0.10]
    ));

    // Cargo pant thigh
    legContent.add(makeMesh(
      new THREE.CylinderGeometry(0.145, 0.125, 0.34, 6),
      matCargoPants,
      [0, 0.78, -0.01]
    ));

    // Outer thigh cargo pocket
    legContent.add(makeMesh(
      new THREE.BoxGeometry(0.06, 0.17, 0.15),
      matCargoPocket,
      [side * 0.14, 0.74, 0.0]
    ));
    // Cargo pocket flap
    legContent.add(makeMesh(
      new THREE.BoxGeometry(0.068, 0.045, 0.155),
      matNavyDark,
      [side * 0.142, 0.81, 0.0]
    ));

    return leg;
  }

  const leftLeg = buildLeg(-1);
  const rightLeg = buildLeg(1);
  lowerBody.add(leftLeg);
  lowerBody.add(rightLeg);

  // Pelvis / Hips
  lowerBody.add(makeMesh(
    new THREE.BoxGeometry(0.54, 0.20, 0.32),
    matCargoPants,
    [0, 0.96, -0.01]
  ));

  // Utility Belt
  lowerBody.add(makeMesh(
    new THREE.BoxGeometry(0.58, 0.085, 0.35),
    matBeltLeather,
    [0, 1.045, -0.01]
  ));

  // Belt Buckle (front +Z)
  lowerBody.add(makeMesh(
    new THREE.BoxGeometry(0.11, 0.095, 0.045),
    matMetal,
    [0, 1.045, 0.17]
  ));

  // --- Hip Gear: Compact Transit Baton (right hip, +X) ---
  const batonGroup = new THREE.Group();
  batonGroup.position.set(0.32, 1.01, -0.02);
  batonGroup.rotation.set(0.28, 0.0, -0.18);
  // Holster clip
  batonGroup.add(makeMesh(
    new THREE.BoxGeometry(0.07, 0.11, 0.08),
    matDarkMetal,
    [0, 0.03, 0]
  ));
  // Baton grip
  batonGroup.add(makeMesh(
    new THREE.CylinderGeometry(0.028, 0.03, 0.16, 6),
    matBootSole,
    [0, -0.06, 0]
  ));
  // Baton metallic shaft
  batonGroup.add(makeMesh(
    new THREE.CylinderGeometry(0.022, 0.026, 0.22, 6),
    matMetal,
    [0, -0.23, 0]
  ));
  // Glowing cyan stun/signal tip ring
  batonGroup.add(makeMesh(
    new THREE.CylinderGeometry(0.025, 0.025, 0.04, 6),
    matCyanStripe,
    [0, -0.32, 0]
  ));
  lowerBody.add(batonGroup);

  // --- Hip Gear: Compact Transit Radio (left-front hip, -X) ---
  const radioGroup = new THREE.Group();
  radioGroup.position.set(-0.31, 1.02, 0.08);
  radioGroup.rotation.set(0.0, 0.25, 0.08);
  // Radio body
  radioGroup.add(makeMesh(
    new THREE.BoxGeometry(0.085, 0.15, 0.065),
    matDarkMetal,
    [0, 0, 0]
  ));
  // Speaker grille
  radioGroup.add(makeMesh(
    new THREE.BoxGeometry(0.06, 0.06, 0.015),
    matBootSole,
    [0, -0.02, 0.034]
  ));
  // Whip antenna
  radioGroup.add(makeMesh(
    new THREE.CylinderGeometry(0.007, 0.01, 0.16, 5),
    matBootSole,
    [-0.02, 0.14, -0.01]
  ));
  // Glowing cyan LED indicator
  const radioLedMesh = makeMesh(
    new THREE.BoxGeometry(0.022, 0.022, 0.016),
    matRadioLed,
    [0.02, 0.045, 0.034]
  );
  radioGroup.add(radioLedMesh);
  lowerBody.add(radioGroup);

  // =========================================================================
  // 2. UPPER BODY (CROPPED NAVY JACKET, "L"-LINE STRIPES, SLING PACK, ARMS, HEAD)
  // =========================================================================
  const upperBody = new THREE.Group();
  upperBody.position.set(0, 1.07, 0);
  group.add(upperBody);

  // Undershirt waist peek beneath cropped jacket
  upperBody.add(makeMesh(
    new THREE.BoxGeometry(0.46, 0.14, 0.29),
    matUndershirt,
    [0, 0.06, -0.01]
  ));

  // Cropped Navy Transit Jacket — main torso (heroic broad-shouldered taper)
  const chestGeo = new THREE.CylinderGeometry(0.32, 0.25, 0.45, 6);
  chestGeo.scale(1.08, 1.0, 0.68);
  upperBody.add(makeMesh(chestGeo, matNavyJacket, [0, 0.34, -0.01]));

  // Jacket front panels (left & right breast plates for crisp boxy RuneScape silhouette)
  upperBody.add(makeMesh(
    new THREE.BoxGeometry(0.24, 0.40, 0.12),
    matNavyJacket,
    [-0.14, 0.34, 0.13]
  ));
  upperBody.add(makeMesh(
    new THREE.BoxGeometry(0.24, 0.40, 0.12),
    matNavyJacket,
    [0.14, 0.34, 0.13]
  ));

  // Center zipper placket
  upperBody.add(makeMesh(
    new THREE.BoxGeometry(0.045, 0.42, 0.04),
    matNavyDark,
    [0, 0.34, 0.185]
  ));

  // Cropped jacket bottom hem band
  upperBody.add(makeMesh(
    new THREE.BoxGeometry(0.54, 0.055, 0.35),
    matNavyDark,
    [0, 0.13, 0.01]
  ));

  // High popped transit collar
  upperBody.add(makeMesh(
    new THREE.CylinderGeometry(0.18, 0.21, 0.11, 6, 1, false),
    matNavyDark,
    [0, 0.57, -0.02]
  ));

  // --- Glowing Cyan Reflective "L"-Line Stripes on Jacket ---
  // Horizontal chest reflective band (front left & right)
  upperBody.add(makeMesh(
    new THREE.BoxGeometry(0.23, 0.042, 0.024),
    matCyanStripe,
    [-0.145, 0.41, 0.192]
  ));
  upperBody.add(makeMesh(
    new THREE.BoxGeometry(0.23, 0.042, 0.024),
    matCyanStripe,
    [0.145, 0.41, 0.192]
  ));

  // Stylized "L" transit stripe on left chest (vertical + foot bar)
  upperBody.add(makeMesh(
    new THREE.BoxGeometry(0.036, 0.14, 0.024),
    matCyanStripe,
    [-0.20, 0.29, 0.192]
  ));
  upperBody.add(makeMesh(
    new THREE.BoxGeometry(0.11, 0.036, 0.024),
    matCyanStripe,
    [-0.163, 0.238, 0.192]
  ));

  // Matching reflective stripe on right lower hem
  upperBody.add(makeMesh(
    new THREE.BoxGeometry(0.16, 0.036, 0.024),
    matCyanStripe,
    [0.15, 0.238, 0.192]
  ));

  // Back glowing cyan "L"-line stripes (horizontal + vertical "L" bar)
  upperBody.add(makeMesh(
    new THREE.BoxGeometry(0.46, 0.042, 0.024),
    matCyanStripe,
    [0, 0.43, -0.205]
  ));
  upperBody.add(makeMesh(
    new THREE.BoxGeometry(0.042, 0.16, 0.024),
    matCyanStripe,
    [-0.11, 0.31, -0.205]
  ));
  upperBody.add(makeMesh(
    new THREE.BoxGeometry(0.16, 0.042, 0.024),
    matCyanStripe,
    [-0.05, 0.25, -0.205]
  ));

  // --- Diagonal Messenger Sling Pack ---
  const slingGroup = new THREE.Group();
  upperBody.add(slingGroup);

  // Front diagonal strap (left shoulder to right hip)
  slingGroup.add(makeMesh(
    new THREE.BoxGeometry(0.095, 0.64, 0.035),
    matPackTrim,
    [0.01, 0.32, 0.205],
    [0, 0, 0.62]
  ));
  // Front strap metallic quick-release buckle
  slingGroup.add(makeMesh(
    new THREE.BoxGeometry(0.11, 0.08, 0.05),
    matMetal,
    [-0.06, 0.38, 0.215],
    [0, 0, 0.62]
  ));
  // Back diagonal strap
  slingGroup.add(makeMesh(
    new THREE.BoxGeometry(0.095, 0.64, 0.035),
    matPackTrim,
    [0.01, 0.32, -0.215],
    [0, 0, -0.62]
  ));
  // Left shoulder pad on strap
  slingGroup.add(makeMesh(
    new THREE.BoxGeometry(0.12, 0.05, 0.22),
    matPackTrim,
    [-0.22, 0.565, 0.0],
    [0, 0, 0.12]
  ));

  // Chunky angled courier satchel on lower back / right-rear hip
  const satchel = new THREE.Group();
  satchel.position.set(0.10, 0.14, -0.28);
  satchel.rotation.set(0.08, -0.22, -0.16);
  // Main satchel body
  satchel.add(makeMesh(
    new THREE.BoxGeometry(0.36, 0.27, 0.15),
    matPackCanvas,
    [0, 0, 0]
  ));
  // Top flap
  satchel.add(makeMesh(
    new THREE.BoxGeometry(0.38, 0.13, 0.165),
    matNavyDark,
    [0, 0.085, -0.005]
  ));
  // Twin buckle straps on flap
  satchel.add(makeMesh(
    new THREE.BoxGeometry(0.045, 0.16, 0.025),
    matBeltLeather,
    [-0.10, 0.02, -0.082]
  ));
  satchel.add(makeMesh(
    new THREE.BoxGeometry(0.045, 0.16, 0.025),
    matBeltLeather,
    [0.10, 0.02, -0.082]
  ));
  // Glowing cyan reflective trim strip along satchel flap
  satchel.add(makeMesh(
    new THREE.BoxGeometry(0.34, 0.028, 0.022),
    matCyanStripe,
    [0, 0.03, -0.086]
  ));
  // Rolled transit map tube strapped under satchel
  satchel.add(makeMesh(
    new THREE.CylinderGeometry(0.038, 0.038, 0.34, 6),
    matPackTrim,
    [0, -0.165, -0.01],
    [0, 0, Math.PI / 2]
  ));
  slingGroup.add(satchel);

  // =========================================================================
  // 3. ARMS & LEATHER FINGERLESS GLOVES
  // =========================================================================
  function buildArm(side) {
    // side: -1 = left, +1 = right
    const arm = new THREE.Group();
    arm.position.set(side * 0.38, 0.49, 0.0);

    // Chunky shoulder cap / jacket sleeve top
    arm.add(makeMesh(
      new THREE.DodecahedronGeometry(0.125, 0),
      matNavyJacket,
      [side * 0.02, 0.0, 0.0]
    ));

    // Upper arm sleeve
    arm.add(makeMesh(
      new THREE.CylinderGeometry(0.098, 0.088, 0.24, 6),
      matNavyJacket,
      [side * 0.04, -0.14, 0.0],
      [0, 0, side * 0.1]
    ));

    // Reflective cyan upper-arm band
    arm.add(makeMesh(
      new THREE.CylinderGeometry(0.096, 0.094, 0.038, 6),
      matCyanStripe,
      [side * 0.045, -0.17, 0.0],
      [0, 0, side * 0.1]
    ));

    // Forearm group (slight athletic bend forward toward +Z)
    const forearm = new THREE.Group();
    forearm.name = side < 0 ? 'leftForearm' : 'rightForearm';
    forearm.position.set(side * 0.06, -0.26, 0.01);
    forearm.rotation.set(-0.28, 0, side * -0.06);
    forearm.userData.restRot = { x: -0.28, y: 0, z: side * -0.06 };
    arm.userData.forearm = forearm;
    arm.add(forearm);

    // Rolled jacket cuff
    forearm.add(makeMesh(
      new THREE.CylinderGeometry(0.088, 0.082, 0.13, 6),
      matNavyDark,
      [0, -0.05, 0]
    ));

    // Exposed forearm skin
    forearm.add(makeMesh(
      new THREE.CylinderGeometry(0.072, 0.064, 0.10, 6),
      matSkin,
      [0, -0.15, 0]
    ));

    // Leather fingerless glove — wrist cuff
    forearm.add(makeMesh(
      new THREE.CylinderGeometry(0.074, 0.072, 0.055, 6),
      matGloveLeather,
      [0, -0.21, 0]
    ));

    // Glove palm / back of hand
    forearm.add(makeMesh(
      new THREE.BoxGeometry(0.095, 0.10, 0.105),
      matGloveLeather,
      [0, -0.27, 0.01]
    ));

    // Armored knuckle ridge
    forearm.add(makeMesh(
      new THREE.BoxGeometry(0.10, 0.032, 0.045),
      matDarkMetal,
      [side * 0.01, -0.305, 0.048]
    ));

    // Exposed fingers (curled chunky block)
    forearm.add(makeMesh(
      new THREE.BoxGeometry(0.082, 0.055, 0.075),
      matSkin,
      [0, -0.34, 0.02]
    ));

    // Thumb (leather base + skin tip)
    forearm.add(makeMesh(
      new THREE.BoxGeometry(0.038, 0.06, 0.045),
      matGloveLeather,
      [side * -0.052, -0.28, 0.05]
    ));
    forearm.add(makeMesh(
      new THREE.BoxGeometry(0.032, 0.038, 0.038),
      matSkin,
      [side * -0.052, -0.32, 0.065]
    ));

    return arm;
  }

  const leftArm = buildArm(-1);
  leftArm.name = 'leftArm';
  leftArm.rotation.set(-0.04, 0, -0.05);
  leftArm.userData.restPos = { x: leftArm.position.x, y: leftArm.position.y, z: leftArm.position.z };
  leftArm.userData.restRot = { x: -0.04, y: 0, z: -0.05 };

  const rightArm = buildArm(1);
  rightArm.name = 'rightArm';
  rightArm.rotation.set(-0.04, 0, 0.05);
  rightArm.userData.restPos = { x: rightArm.position.x, y: rightArm.position.y, z: rightArm.position.z };
  rightArm.userData.restRot = { x: -0.04, y: 0, z: 0.05 };

  upperBody.add(leftArm);
  upperBody.add(rightArm);

  // =========================================================================
  // 4. SCULPTED HEAD, SHORT HAIR & GLOWING CYAN HEADLAMP BAND
  // =========================================================================
  const headGroup = new THREE.Group();
  headGroup.position.set(0, 0.59, 0.01); // world y ~ 1.66
  upperBody.add(headGroup);

  // Neck
  headGroup.add(makeMesh(
    new THREE.CylinderGeometry(0.082, 0.095, 0.11, 6),
    matSkin,
    [0, 0.04, 0]
  ));

  // Main sculpted cranium & face block
  headGroup.add(makeMesh(
    new THREE.BoxGeometry(0.32, 0.34, 0.33),
    matSkin,
    [0, 0.25, 0.01]
  ));

  // Tapered chin / jaw
  headGroup.add(makeMesh(
    new THREE.BoxGeometry(0.24, 0.09, 0.27),
    matSkin,
    [0, 0.085, 0.02]
  ));

  // Nose bridge
  headGroup.add(makeMesh(
    new THREE.BoxGeometry(0.05, 0.075, 0.06),
    matSkin,
    [0, 0.22, 0.185]
  ));

  // Ears
  headGroup.add(makeMesh(
    new THREE.BoxGeometry(0.045, 0.09, 0.065),
    matSkin,
    [-0.175, 0.24, 0.0]
  ));
  headGroup.add(makeMesh(
    new THREE.BoxGeometry(0.045, 0.09, 0.065),
    matSkin,
    [0.175, 0.24, 0.0]
  ));

  // Eyes (facing +Z)
  [-1, 1].forEach((side) => {
    headGroup.add(makeMesh(
      new THREE.BoxGeometry(0.068, 0.042, 0.02),
      matEyeWhite,
      [side * 0.075, 0.265, 0.17]
    ));
    headGroup.add(makeMesh(
      new THREE.BoxGeometry(0.036, 0.038, 0.025),
      matEyeDark,
      [side * 0.072, 0.265, 0.175]
    ));
    // Determined brow
    headGroup.add(makeMesh(
      new THREE.BoxGeometry(0.085, 0.024, 0.03),
      matHair,
      [side * 0.076, 0.305, 0.178],
      [0, 0, side * -0.1]
    ));
  });

  // Short sculpted hair (layered low-poly blocks, top reaches world y ~ 2.20)
  // Crown volume
  headGroup.add(makeMesh(
    new THREE.BoxGeometry(0.355, 0.15, 0.365),
    matHair,
    [0, 0.435, -0.005]
  ));
  // Swept top crest
  headGroup.add(makeMesh(
    new THREE.BoxGeometry(0.28, 0.08, 0.31),
    matHair,
    [0.01, 0.51, 0.01],
    [0.08, 0, -0.08]
  ));
  // Back hair taper
  headGroup.add(makeMesh(
    new THREE.BoxGeometry(0.34, 0.24, 0.10),
    matHair,
    [0, 0.29, -0.145]
  ));
  // Side temple cuts
  headGroup.add(makeMesh(
    new THREE.BoxGeometry(0.055, 0.14, 0.20),
    matHair,
    [-0.165, 0.35, -0.03]
  ));
  headGroup.add(makeMesh(
    new THREE.BoxGeometry(0.055, 0.14, 0.20),
    matHair,
    [0.165, 0.35, -0.03]
  ));
  // Short angled front bangs above headlamp
  headGroup.add(makeMesh(
    new THREE.BoxGeometry(0.26, 0.065, 0.08),
    matHair,
    [-0.04, 0.43, 0.165],
    [0, 0, 0.12]
  ));

  // --- Glowing Cyan Headlamp Band on Forehead ---
  // Elastic band wrapping around head
  headGroup.add(makeMesh(
    new THREE.BoxGeometry(0.37, 0.055, 0.375),
    matHeadband,
    [0, 0.355, 0.005]
  ));
  // Side cyan accent strips on band
  headGroup.add(makeMesh(
    new THREE.BoxGeometry(0.378, 0.022, 0.22),
    matCyanStripe,
    [0, 0.355, 0.01]
  ));
  // Headlamp front housing
  headGroup.add(makeMesh(
    new THREE.BoxGeometry(0.14, 0.082, 0.065),
    matDarkMetal,
    [0, 0.358, 0.195]
  ));
  // Glowing cyan headlamp lens
  const headlampLens = makeMesh(
    new THREE.BoxGeometry(0.105, 0.052, 0.03),
    matHeadlampLens,
    [0, 0.358, 0.222]
  );
  headGroup.add(headlampLens);
  // Side battery pod on right temple
  headGroup.add(makeMesh(
    new THREE.BoxGeometry(0.045, 0.065, 0.085),
    matDarkMetal,
    [0.195, 0.358, -0.02]
  ));

  // =========================================================================
  // 5. MAGICKA 2-STYLE VFX: GROUND TELEGRAPH RING & 6 ORBITING KINETIC SPARKS
  // =========================================================================
  const ringGroup = new THREE.Group();
  ringGroup.position.set(0, 0.04, 0);
  group.add(ringGroup);

  // Outer glowing cyan ring (low-poly flattened torus)
  const outerRingGeo = new THREE.TorusGeometry(0.86, 0.032, 4, 24);
  outerRingGeo.rotateX(Math.PI / 2);
  ringGroup.add(makeMesh(outerRingGeo, matRingMain, [0, 0, 0], null, [1, 0.22, 1]));

  // Inner glowing cyan ring
  const innerRingGeo = new THREE.TorusGeometry(0.68, 0.018, 4, 20);
  innerRingGeo.rotateX(Math.PI / 2);
  ringGroup.add(makeMesh(innerRingGeo, matRingAccent, [0, 0, 0], null, [1, 0.22, 1]));

  // 8 radial transit-compass tick markers around the telegraph ring
  for (let i = 0; i < 8; i++) {
    const angle = (i / 8) * Math.PI * 2;
    const isCardinal = i % 2 === 0;
    const tickLen = isCardinal ? 0.16 : 0.09;
    const tickWidth = isCardinal ? 0.05 : 0.03;
    const r = isCardinal ? 0.80 : 0.77;
    ringGroup.add(makeMesh(
      new THREE.BoxGeometry(tickWidth, 0.014, tickLen),
      isCardinal ? matRingAccent : matRingMain,
      [Math.sin(angle) * r, 0.002, Math.cos(angle) * r],
      [0, angle, 0]
    ));
  }

  // 6 Orbiting Kinetic Spark Octahedrons
  const sparks = [];
  const sparkCount = 6;
  const sparkGeo = new THREE.OctahedronGeometry(0.062, 0);

  for (let i = 0; i < sparkCount; i++) {
    const mat = matSparkBase.clone();
    const mesh = makeMesh(sparkGeo, mat);
    group.add(mesh);
    sparks.push({
      mesh,
      mat,
      baseAngle: (i / sparkCount) * Math.PI * 2,
      orbitRadius: 0.76 + (i % 2) * 0.14,
      orbitSpeed: 1.05 + (i % 3) * 0.18,
      baseY: 0.28 + (i / sparkCount) * 1.05,
      riseAmp: 0.22 + (i % 2) * 0.08,
      phase: i * 1.15,
    });
  }

  // =========================================================================
  // 6. ARTICULATION METADATA & FLUID IDLE ANIMATION LOOP
  // =========================================================================
  upperBody.name = 'torso';
  upperBody.userData.restPos = { x: upperBody.position.x, y: upperBody.position.y, z: upperBody.position.z };
  upperBody.userData.restRot = { x: 0, y: 0, z: 0 };

  headGroup.name = 'head';
  headGroup.userData.restPos = { x: headGroup.position.x, y: headGroup.position.y, z: headGroup.position.z };
  headGroup.userData.restRot = { x: 0, y: 0, z: 0 };

  satchel.name = 'sling';
  satchel.userData.restPos = { x: satchel.position.x, y: satchel.position.y, z: satchel.position.z };
  satchel.userData.restRot = { x: satchel.rotation.x, y: satchel.rotation.y, z: satchel.rotation.z };

  batonGroup.name = 'baton';
  batonGroup.userData.restRot = { x: batonGroup.rotation.x, y: batonGroup.rotation.y, z: batonGroup.rotation.z };

  radioGroup.name = 'radio';
  radioGroup.userData.restRot = { x: radioGroup.rotation.x, y: radioGroup.rotation.y, z: radioGroup.rotation.z };

  // Expose articulated limb pivots for external locomotion/combat animators (fluid-animator.js)
  group.userData.limbs = {
    torso: upperBody,
    head: headGroup,
    leftArm,
    rightArm,
    leftLeg,
    rightLeg,
    sling: satchel,
    baton: batonGroup,
    radio: radioGroup,
  };

  const baseUpperX = upperBody.position.x;
  const baseUpperY = upperBody.position.y;
  const baseHeadY = headGroup.position.y;
  const leftForearm = leftArm.userData.forearm;
  const rightForearm = rightArm.userData.forearm;
  const leftLegRest = leftLeg.userData.restRot;
  const rightLegRest = rightLeg.userData.restRot;
  const leftArmRest = leftArm.userData.restRot;
  const rightArmRest = rightArm.userData.restRot;
  const leftForearmRest = leftForearm.userData.restRot;
  const rightForearmRest = rightForearm.userData.restRot;
  const satchelRest = satchel.userData.restRot;
  const batonRest = batonGroup.userData.restRot;
  const radioRest = radioGroup.userData.restRot;

  function update(t) {
    const time = typeof t === 'number' && Number.isFinite(t) ? t : 0;

    // Multi-harmonic chest breathing (organic inhale fullness + slow cadence drift)
    const breathPrimary = Math.sin(time * 2.15);
    const breathHarmonic = Math.sin(time * 4.3 + 0.65) * 0.24;
    const breathSlow = Math.sin(time * 0.62) * 0.14;
    const breath = breathPrimary * 0.78 + breathHarmonic + breathSlow;
    const bob = Math.sin(time * 2.15 - 0.38) * 0.8 + Math.sin(time * 4.3 - 0.1) * 0.2;

    // Gentle lateral weight shift & torso micro-twist (keeps feet planted at y = 0)
    const weightShift = Math.sin(time * 0.78) * 0.75 + Math.sin(time * 1.56 + 0.9) * 0.25;
    const torsoTwist = Math.sin(time * 0.55 + 0.4) * 0.026 + Math.sin(time * 1.15 - 0.5) * 0.008;

    upperBody.position.x = baseUpperX + weightShift * 0.014;
    upperBody.position.y = baseUpperY + bob * 0.02;
    upperBody.scale.set(
      1 + breath * 0.015,
      1 + breath * 0.012,
      1 + breath * 0.019
    );
    upperBody.rotation.set(
      -breath * 0.014 + Math.sin(time * 1.08) * 0.006,
      torsoTwist,
      weightShift * 0.022
    );

    // Keep legs grounded cleanly at rest pose during idle (fluid-animator drives stride)
    leftLeg.rotation.set(leftLegRest.x, leftLegRest.y, leftLegRest.z);
    rightLeg.rotation.set(rightLegRest.x, rightLegRest.y, rightLegRest.z);

    // Fluid counter-swinging arms with phase-lagged elbow flex
    const armSwing = Math.sin(time * 2.15 + 0.32) * 0.75 + Math.sin(time * 0.78 + 0.6) * 0.25;
    const elbowLag = Math.sin(time * 2.15 - 0.35);
    leftArm.rotation.set(
      leftArmRest.x + armSwing * 0.065,
      leftArmRest.y + weightShift * 0.02,
      leftArmRest.z + breath * 0.024 - weightShift * 0.012
    );
    rightArm.rotation.set(
      rightArmRest.x - armSwing * 0.065,
      rightArmRest.y + weightShift * 0.02,
      rightArmRest.z - breath * 0.024 - weightShift * 0.012
    );
    leftForearm.rotation.set(
      leftForearmRest.x - elbowLag * 0.045,
      leftForearmRest.y,
      leftForearmRest.z
    );
    rightForearm.rotation.set(
      rightForearmRest.x + elbowLag * 0.045,
      rightForearmRest.y,
      rightForearmRest.z
    );

    // Subtle courier head glance (multi-harmonic look + counter-balance tilt)
    headGroup.position.y = baseHeadY + breath * 0.007;
    headGroup.rotation.set(
      Math.sin(time * 1.15 + 0.3) * 0.024 - breath * 0.011,
      Math.sin(time * 0.68) * 0.078 + Math.sin(time * 1.42 + 1.1) * 0.026,
      -weightShift * 0.018 + Math.sin(time * 0.85 + 2.0) * 0.014
    );

    // Smooth secondary gear sway: diagonal messenger satchel, hip baton & radio
    const gearSway = Math.sin(time * 1.56 + 0.25) * 0.6 + Math.sin(time * 0.78 - 0.55) * 0.4;
    satchel.rotation.set(
      satchelRest.x + Math.sin(time * 2.15 - 0.65) * 0.032,
      satchelRest.y + gearSway * 0.026,
      satchelRest.z + gearSway * 0.042
    );
    batonGroup.rotation.set(
      batonRest.x + Math.sin(time * 1.56 - 0.4) * 0.035,
      batonRest.y,
      batonRest.z + weightShift * 0.03
    );
    radioGroup.rotation.set(
      radioRest.x + Math.sin(time * 2.15 - 0.3) * 0.015,
      radioRest.y,
      radioRest.z - weightShift * 0.018
    );

    // Smooth headlamp, reflective cyan stripe & radio telemetry pulse
    const lampPulse = 0.5 + 0.5 * Math.sin(time * 3.4) * 0.72 + 0.5 * Math.sin(time * 6.8 + 0.5) * 0.28;
    const radioPing = Math.pow(0.5 + 0.5 * Math.sin(time * 3.6), 3);
    matHeadlampLens.emissiveIntensity = 1.45 + lampPulse * 0.9;
    matCyanStripe.emissiveIntensity = 0.72 + lampPulse * 0.34;
    matRadioLed.emissiveIntensity = 0.75 + radioPing * 1.25;

    // Smooth multi-harmonic rune aura pulse on cyan ground telegraph ring (y = 0.04)
    const auraWave = Math.sin(time * 2.4) * 0.7 + Math.sin(time * 4.8 + 0.7) * 0.3;
    ringGroup.rotation.y = time * 0.52;
    const ringPulse = 1 + auraWave * 0.028;
    ringGroup.scale.set(ringPulse, 1, ringPulse);
    matRingMain.emissiveIntensity = 1.12 + auraWave * 0.34;
    matRingAccent.emissiveIntensity = 1.45 + Math.sin(time * 2.4 + 0.85) * 0.42;

    // 6 orbiting kinetic spark octahedrons — smooth orbit, harmonic rise, pulse & spin
    for (let i = 0; i < sparks.length; i++) {
      const s = sparks[i];
      const angle = s.baseAngle + time * s.orbitSpeed;
      const rise = Math.sin(time * 1.7 + s.phase) * 0.78 + Math.sin(time * 3.4 + s.phase * 1.5) * 0.22;
      const radialBreath = Math.sin(time * 2.1 + s.phase) * 0.045;
      const pulse = 0.5 + 0.5 * Math.sin(time * 3.8 + s.phase);

      s.mesh.position.set(
        Math.cos(angle) * (s.orbitRadius + radialBreath),
        s.baseY + rise * s.riseAmp,
        Math.sin(angle) * (s.orbitRadius + radialBreath)
      );
      s.mesh.rotation.x = time * 2.0 + s.phase;
      s.mesh.rotation.y = time * 2.7 + s.phase;

      const scaleVal = 0.8 + pulse * 0.38;
      s.mesh.scale.set(scaleVal, scaleVal * 1.25, scaleVal);
      s.mat.emissiveIntensity = 1.15 + pulse * 1.05;
    }
  }

  // Initialize pose at t = 0
  update(0);

  return { group, update };
}
