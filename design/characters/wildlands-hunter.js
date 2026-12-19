/**
 * Kaelen "Briar" Thorne — Forest / Wildlands Scavenger & Hunter
 * Stylized low-poly 3D Three.js character model (RuneScape & Magicka 2 chunky isometric proportions).
 *
 * Contract:
 *   export function createCharacter(THREE) -> { group, update(t) }
 *   - Zero imports
 *   - Feet resting cleanly at y = 0, total height ~2.2 units, facing +Z
 *   - MeshStandardMaterial with flatShading: true, castShadow & receiveShadow on all meshes
 */

export function createCharacter(THREE) {
  const group = new THREE.Group();
  group.name = 'KaelenBriarThorne';

  // --- Shared Materials (flatShading: true) ---
  const mat = (color, opts = {}) =>
    new THREE.MeshStandardMaterial({
      color,
      flatShading: true,
      roughness: opts.roughness !== undefined ? opts.roughness : 0.85,
      metalness: opts.metalness !== undefined ? opts.metalness : 0.08,
      emissive: opts.emissive !== undefined ? opts.emissive : 0x000000,
      emissiveIntensity: opts.emissiveIntensity !== undefined ? opts.emissiveIntensity : 0,
      transparent: opts.transparent || false,
      opacity: opts.opacity !== undefined ? opts.opacity : 1,
      side: opts.side !== undefined ? opts.side : THREE.FrontSide,
    });

  const materials = {
    bootSole: mat(0x1f1610, { roughness: 0.95 }),
    bootLeather: mat(0x3a2516, { roughness: 0.85 }),
    shinWrap: mat(0x5b4129, { roughness: 0.9 }),
    shinGuard: mat(0x4b3623, { roughness: 0.78 }),
    trousers: mat(0x3d3428, { roughness: 0.92 }),
    tunic: mat(0x332d23, { roughness: 0.9 }),
    poncho: mat(0x2e5939, { roughness: 0.88 }),
    ponchoDark: mat(0x23452c, { roughness: 0.9 }),
    mossTrim: mat(0x4ade80, { roughness: 0.72, emissive: 0x14532d, emissiveIntensity: 0.2 }),
    bandolier: mat(0x54321c, { roughness: 0.8 }),
    leatherDark: mat(0x3c2313, { roughness: 0.82 }),
    brass: mat(0xc49a45, { roughness: 0.38, metalness: 0.72 }),
    steel: mat(0x7c858c, { roughness: 0.4, metalness: 0.68 }),
    bone: mat(0xe6dcc5, { roughness: 0.7 }),
    twine: mat(0x7c6042, { roughness: 0.95 }),
    skin: mat(0xd29f78, { roughness: 0.82 }),
    beard: mat(0x38261a, { roughness: 0.92 }),
    eyeDark: mat(0x1a1410, { roughness: 0.5 }),
    eyeGlint: mat(0x86efac, { roughness: 0.3, emissive: 0x4ade80, emissiveIntensity: 0.6 }),
    hat: mat(0x6b4c30, { roughness: 0.88 }),
    hatBand: mat(0x392313, { roughness: 0.82 }),
    bowWood: mat(0x5c3c22, { roughness: 0.78 }),
    bowRiser: mat(0x362417, { roughness: 0.75 }),
    bowString: mat(0xd8d2c4, { roughness: 0.9 }),
    arrowShaft: mat(0x8c643c, { roughness: 0.85 }),
    emeraldGlow: mat(0x4ade80, {
      roughness: 0.35,
      metalness: 0.1,
      emissive: 0x22c55e,
      emissiveIntensity: 1.35,
      transparent: true,
      opacity: 0.85,
      side: THREE.DoubleSide,
    }),
    emeraldRingSubtle: mat(0x34d399, {
      roughness: 0.4,
      emissive: 0x10b981,
      emissiveIntensity: 1.0,
      transparent: true,
      opacity: 0.5,
      side: THREE.DoubleSide,
    }),
    emeraldSpore: mat(0x4ade80, {
      roughness: 0.25,
      emissive: 0x4ade80,
      emissiveIntensity: 1.5,
      transparent: true,
      opacity: 0.9,
    }),
  };

  // Helper to create a shadow-casting, shadow-receiving mesh
  function makeMesh(geometry, material, pos, rot, scale) {
    const mesh = new THREE.Mesh(geometry, material);
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    if (pos) mesh.position.set(pos[0], pos[1], pos[2]);
    if (rot) mesh.rotation.set(rot[0], rot[1], rot[2]);
    if (scale) mesh.scale.set(scale[0], scale[1], scale[2]);
    return mesh;
  }

  // =========================================================================
  // 1. LOWER BODY: Chunky Wrapped Shin-Guard Boots & Rugged Trousers (y = 0..0.98)
  // =========================================================================
  const lowerBody = new THREE.Group();
  group.add(lowerBody);

  function buildLeg(side) {
    // side: -1 = right (-X), +1 = left (+X)
    // Pivot cleanly at the hip joint (y = 0.88) so stride/sprint rotations swing from the hip
    const hipY = 0.88;
    const leg = new THREE.Group();
    leg.name = side < 0 ? 'rightLeg' : 'leftLeg';
    const xOff = side * 0.165;
    leg.position.set(xOff, hipY, 0);
    leg.userData.restPos = { x: xOff, y: hipY, z: 0 };
    leg.userData.restRot = { x: 0, y: 0, z: 0 };

    const legContent = new THREE.Group();
    legContent.position.set(0, -hipY, 0);
    leg.add(legContent);

    // Boot sole — bottom rests cleanly at y = 0.00
    legContent.add(
      makeMesh(
        new THREE.BoxGeometry(0.19, 0.06, 0.31),
        materials.bootSole,
        [0, 0.03, 0.04]
      )
    );

    // Boot foot upper + chunky toe cap
    legContent.add(
      makeMesh(
        new THREE.BoxGeometry(0.17, 0.12, 0.27),
        materials.bootLeather,
        [0, 0.11, 0.03]
      )
    );
    legContent.add(
      makeMesh(
        new THREE.BoxGeometry(0.15, 0.08, 0.11),
        materials.bootLeather,
        [0, 0.09, 0.14],
        [0.18, 0, 0]
      )
    );

    // Lower boot shaft / ankle
    legContent.add(
      makeMesh(
        new THREE.CylinderGeometry(0.088, 0.095, 0.34, 7),
        materials.bootLeather,
        [0, 0.32, 0]
      )
    );

    // Wrapped shin-guard cloth/leather bands (3 criss-cross layers)
    for (let i = 0; i < 3; i++) {
      const yBand = 0.21 + i * 0.095;
      const tilt = (i % 2 === 0 ? 1 : -1) * 0.14 * side;
      legContent.add(
        makeMesh(
          new THREE.CylinderGeometry(0.098, 0.102, 0.065, 7),
          materials.shinWrap,
          [0, yBand, 0.005],
          [0.05, 0, tilt]
        )
      );
    }

    // Front reinforced leather shin-guard plate
    legContent.add(
      makeMesh(
        new THREE.BoxGeometry(0.13, 0.28, 0.065),
        materials.shinGuard,
        [0, 0.35, 0.075],
        [-0.08, 0, 0]
      )
    );

    // Brass boot buckle on outer side
    legContent.add(
      makeMesh(
        new THREE.BoxGeometry(0.03, 0.045, 0.055),
        materials.brass,
        [side * 0.095, 0.41, 0.01]
      )
    );

    // Rugged knee pad
    legContent.add(
      makeMesh(
        new THREE.DodecahedronGeometry(0.085, 0),
        materials.shinGuard,
        [0, 0.54, 0.055],
        [0, 0, 0],
        [1.0, 0.9, 0.65]
      )
    );

    // Rugged trouser thigh (chunky tapered cylinder)
    legContent.add(
      makeMesh(
        new THREE.CylinderGeometry(0.125, 0.102, 0.4, 7),
        materials.trousers,
        [0, 0.72, 0]
      )
    );

    // Thigh strap + utility pouch on outer thigh
    legContent.add(
      makeMesh(
        new THREE.CylinderGeometry(0.126, 0.12, 0.045, 7),
        materials.leatherDark,
        [0, 0.72, 0]
      )
    );
    if (side === -1) {
      // Right thigh scavenger pouch
      legContent.add(
        makeMesh(
          new THREE.BoxGeometry(0.07, 0.13, 0.12),
          materials.bandolier,
          [-0.13, 0.72, 0.01]
        )
      );
      legContent.add(
        makeMesh(
          new THREE.BoxGeometry(0.025, 0.03, 0.03),
          materials.brass,
          [-0.165, 0.74, 0.01]
        )
      );
    } else {
      // Left thigh hunting knife sheath
      legContent.add(
        makeMesh(
          new THREE.BoxGeometry(0.045, 0.18, 0.065),
          materials.leatherDark,
          [0.125, 0.7, 0.02],
          [0.12, 0, -0.1]
        )
      );
      legContent.add(
        makeMesh(
          new THREE.CylinderGeometry(0.018, 0.022, 0.08, 6),
          materials.bone,
          [0.135, 0.81, 0.035],
          [0.12, 0, -0.1]
        )
      );
    }

    return leg;
  }

  const rightLeg = buildLeg(-1);
  const leftLeg = buildLeg(1);
  lowerBody.add(rightLeg);
  lowerBody.add(leftLeg);

  // Pelvis / hip block
  lowerBody.add(
    makeMesh(
      new THREE.BoxGeometry(0.5, 0.2, 0.3),
      materials.trousers,
      [0, 0.92, 0]
    )
  );

  // =========================================================================
  // 2. UPPER BODY (pivots at waist y = 0.98 for idle breathing)
  // =========================================================================
  const upperBody = new THREE.Group();
  upperBody.position.set(0, 0.98, 0);
  group.add(upperBody);

  // Rugged utility belt at waist (local y = 0.02 -> world y = 1.00)
  upperBody.add(
    makeMesh(
      new THREE.BoxGeometry(0.54, 0.095, 0.34),
      materials.leatherDark,
      [0, 0.02, 0]
    )
  );
  // Brass belt buckle
  upperBody.add(
    makeMesh(
      new THREE.BoxGeometry(0.11, 0.085, 0.045),
      materials.brass,
      [0, 0.02, 0.175]
    )
  );
  // Small belt pouches
  upperBody.add(
    makeMesh(
      new THREE.BoxGeometry(0.11, 0.11, 0.08),
      materials.bandolier,
      [-0.22, 0.0, 0.14]
    )
  );
  upperBody.add(
    makeMesh(
      new THREE.BoxGeometry(0.1, 0.1, 0.08),
      materials.bandolier,
      [0.23, 0.0, 0.12]
    )
  );

  // Inner rugged tunic torso (chunky heroic trapezoid)
  const torsoMesh = makeMesh(
    new THREE.CylinderGeometry(0.28, 0.23, 0.5, 7),
    materials.tunic,
    [0, 0.29, 0],
    [0, Math.PI / 7, 0],
    [1.15, 1.0, 0.78]
  );
  upperBody.add(torsoMesh);

  // Broad shoulder block under poncho
  upperBody.add(
    makeMesh(
      new THREE.BoxGeometry(0.68, 0.16, 0.34),
      materials.tunic,
      [0, 0.46, 0]
    )
  );

  // =========================================================================
  // 3. LAYERED OLIVE-GREEN CANVAS PONCHO (#2e5939) WITH MOSS-GREEN (#4ade80) TRIM
  // =========================================================================
  const ponchoGroup = new THREE.Group();
  ponchoGroup.position.set(0, 0.48, 0);
  upperBody.add(ponchoGroup);

  // Upper shoulder mantle (faceted wide cone/capelet)
  ponchoGroup.add(
    makeMesh(
      new THREE.CylinderGeometry(0.21, 0.47, 0.28, 8),
      materials.poncho,
      [0, -0.05, 0],
      [0, Math.PI / 8, 0],
      [1.08, 1.0, 0.86]
    )
  );

  // Moss-green shoulder mantle hem trim
  ponchoGroup.add(
    makeMesh(
      new THREE.CylinderGeometry(0.455, 0.485, 0.045, 8),
      materials.mossTrim,
      [0, -0.19, 0],
      [0, Math.PI / 8, 0],
      [1.08, 1.0, 0.86]
    )
  );

  // Lower layered poncho skirt / mid-drape
  ponchoGroup.add(
    makeMesh(
      new THREE.CylinderGeometry(0.36, 0.46, 0.26, 8),
      materials.ponchoDark,
      [0, -0.3, 0],
      [0, Math.PI / 8, 0],
      [1.04, 1.0, 0.82]
    )
  );

  // Front poncho V-flap (hangs down over belt)
  const frontFlap = new THREE.Group();
  frontFlap.position.set(0, -0.22, 0.24);
  ponchoGroup.add(frontFlap);

  frontFlap.add(
    makeMesh(
      new THREE.ConeGeometry(0.24, 0.34, 4),
      materials.poncho,
      [0, -0.16, 0.03],
      [Math.PI - 0.14, Math.PI / 4, 0],
      [1.15, 1.0, 0.32]
    )
  );
  // Moss-green V-trim along front flap edges
  frontFlap.add(
    makeMesh(
      new THREE.BoxGeometry(0.23, 0.036, 0.035),
      materials.mossTrim,
      [-0.085, -0.17, 0.075],
      [-0.14, 0, -0.82]
    )
  );
  frontFlap.add(
    makeMesh(
      new THREE.BoxGeometry(0.23, 0.036, 0.035),
      materials.mossTrim,
      [0.085, -0.17, 0.075],
      [-0.14, 0, 0.82]
    )
  );

  // Back poncho V-drape (slightly longer ranger cloak tail)
  const backFlap = new THREE.Group();
  backFlap.position.set(0, -0.2, -0.22);
  ponchoGroup.add(backFlap);

  backFlap.add(
    makeMesh(
      new THREE.ConeGeometry(0.3, 0.48, 4),
      materials.poncho,
      [0, -0.22, -0.05],
      [Math.PI + 0.16, Math.PI / 4, 0],
      [1.2, 1.0, 0.3]
    )
  );
  // Moss-green trim along back drape
  backFlap.add(
    makeMesh(
      new THREE.BoxGeometry(0.32, 0.038, 0.035),
      materials.mossTrim,
      [-0.11, -0.24, -0.1],
      [0.16, 0, -0.85]
    )
  );
  backFlap.add(
    makeMesh(
      new THREE.BoxGeometry(0.32, 0.038, 0.035),
      materials.mossTrim,
      [0.11, -0.24, -0.1],
      [0.16, 0, 0.85]
    )
  );

  // High layered poncho cowl / collar around neck
  ponchoGroup.add(
    makeMesh(
      new THREE.CylinderGeometry(0.22, 0.25, 0.12, 8),
      materials.ponchoDark,
      [0, 0.08, 0.01]
    )
  );
  ponchoGroup.add(
    makeMesh(
      new THREE.TorusGeometry(0.21, 0.028, 5, 8),
      materials.mossTrim,
      [0, 0.13, 0.01],
      [Math.PI / 2, 0, 0]
    )
  );

  // =========================================================================
  // 4. DIAGONAL LEATHER BANDOLIER WITH BONE TALISMAN
  // =========================================================================
  const bandolierGroup = new THREE.Group();
  bandolierGroup.position.set(0, 0.28, 0);
  upperBody.add(bandolierGroup);

  // Front diagonal leather strap (left shoulder +X to right hip -X)
  bandolierGroup.add(
    makeMesh(
      new THREE.BoxGeometry(0.085, 0.66, 0.04),
      materials.bandolier,
      [0.0, 0.02, 0.255],
      [0.12, 0, -0.58]
    )
  );
  // Back diagonal leather strap
  bandolierGroup.add(
    makeMesh(
      new THREE.BoxGeometry(0.085, 0.66, 0.04),
      materials.bandolier,
      [0.0, 0.02, -0.245],
      [-0.12, 0, -0.58]
    )
  );
  // Left shoulder bridge of bandolier
  bandolierGroup.add(
    makeMesh(
      new THREE.BoxGeometry(0.1, 0.06, 0.44),
      materials.bandolier,
      [0.2, 0.26, 0.0],
      [0, 0, -0.2]
    )
  );

  // Bandolier brass studs & small ammo/herb vials
  for (let i = 0; i < 3; i++) {
    const t = -0.18 + i * 0.17;
    bandolierGroup.add(
      makeMesh(
        new THREE.BoxGeometry(0.045, 0.032, 0.055),
        materials.brass,
        [t * 0.68, t * 1.12 + 0.03, 0.275],
        [0.12, 0, -0.58]
      )
    );
  }

  // Bone Talisman hanging on chest from the bandolier
  const talisman = new THREE.Group();
  talisman.position.set(0.04, 0.05, 0.295);
  bandolierGroup.add(talisman);

  // Twine cord loop
  talisman.add(
    makeMesh(
      new THREE.TorusGeometry(0.038, 0.011, 5, 6),
      materials.twine,
      [0, 0.035, 0]
    )
  );
  // Carved bone fang / curved tooth centerpiece
  talisman.add(
    makeMesh(
      new THREE.ConeGeometry(0.036, 0.135, 5),
      materials.bone,
      [0, -0.045, 0.01],
      [Math.PI, 0, 0.12]
    )
  );
  // Secondary smaller bone tooth flanking it
  talisman.add(
    makeMesh(
      new THREE.ConeGeometry(0.022, 0.085, 5),
      materials.bone,
      [-0.04, -0.025, 0.005],
      [Math.PI, 0, -0.35]
    )
  );
  talisman.add(
    makeMesh(
      new THREE.ConeGeometry(0.022, 0.085, 5),
      materials.bone,
      [0.042, -0.025, 0.005],
      [Math.PI, 0, 0.42]
    )
  );
  // Glowing emerald tracker bead set in the talisman binding
  talisman.add(
    makeMesh(
      new THREE.OctahedronGeometry(0.024, 0),
      materials.emeraldSpore,
      [0, 0.01, 0.022]
    )
  );

  // =========================================================================
  // 5. CHUNKY ARMS, BRACERS & GLOVED HANDS
  // =========================================================================
  function buildArm(side) {
    // side: -1 = right (-X), +1 = left (+X)
    const arm = new THREE.Group();
    arm.position.set(side * 0.37, 0.44, 0);

    // Shoulder sleeve under poncho
    arm.add(
      makeMesh(
        new THREE.DodecahedronGeometry(0.11, 0),
        materials.ponchoDark,
        [side * 0.02, -0.02, 0]
      )
    );

    // Upper arm
    arm.add(
      makeMesh(
        new THREE.CylinderGeometry(0.082, 0.075, 0.28, 7),
        materials.tunic,
        [side * 0.04, -0.16, 0],
        [0, 0, side * 0.14]
      )
    );

    // Forearm with wrapped leather archer bracer
    const forearm = new THREE.Group();
    forearm.name = side < 0 ? 'rightForearm' : 'leftForearm';
    forearm.position.set(side * 0.06, -0.3, 0.02);
    forearm.rotation.set(-0.22, 0, side * 0.06);
    forearm.userData.restRot = { x: -0.22, y: 0, z: side * 0.06 };
    arm.userData.forearm = forearm;
    arm.add(forearm);

    forearm.add(
      makeMesh(
        new THREE.CylinderGeometry(0.075, 0.068, 0.24, 7),
        materials.bandolier,
        [0, -0.11, 0]
      )
    );
    // Bracer straps
    forearm.add(
      makeMesh(
        new THREE.CylinderGeometry(0.082, 0.082, 0.032, 7),
        materials.leatherDark,
        [0, -0.06, 0]
      )
    );
    forearm.add(
      makeMesh(
        new THREE.CylinderGeometry(0.078, 0.078, 0.032, 7),
        materials.leatherDark,
        [0, -0.16, 0]
      )
    );
    // Moss-green cuff accent on left archer bracer
    if (side === 1) {
      forearm.add(
        makeMesh(
          new THREE.BoxGeometry(0.035, 0.18, 0.075),
          materials.mossTrim,
          [0.065, -0.11, 0.02]
        )
      );
    }

    // Chunky gloved hand
    forearm.add(
      makeMesh(
        new THREE.BoxGeometry(0.11, 0.12, 0.12),
        materials.bootLeather,
        [0, -0.26, 0.015]
      )
    );
    // Thumb
    forearm.add(
      makeMesh(
        new THREE.BoxGeometry(0.045, 0.06, 0.05),
        materials.bootLeather,
        [-side * 0.055, -0.25, 0.06],
        [0.3, 0, 0]
      )
    );

    return arm;
  }

  const rightArm = buildArm(-1);
  rightArm.name = 'rightArm';
  rightArm.rotation.set(0, 0, -0.04);
  rightArm.userData.restPos = { x: rightArm.position.x, y: rightArm.position.y, z: rightArm.position.z };
  rightArm.userData.restRot = { x: 0, y: 0, z: -0.04 };

  const leftArm = buildArm(1);
  leftArm.name = 'leftArm';
  leftArm.rotation.set(0, 0, 0.04);
  leftArm.userData.restPos = { x: leftArm.position.x, y: leftArm.position.y, z: leftArm.position.z };
  leftArm.userData.restRot = { x: 0, y: 0, z: 0.04 };

  upperBody.add(rightArm);
  upperBody.add(leftArm);

  // =========================================================================
  // 6. HEAD, WEATHERED FACE & WIDE-BRIM RANGER TRAIL HAT (#6b4c30)
  // =========================================================================
  const headGroup = new THREE.Group();
  headGroup.position.set(0, 0.62, 0.01); // world y = 1.60
  upperBody.add(headGroup);

  // Neck
  headGroup.add(
    makeMesh(
      new THREE.CylinderGeometry(0.095, 0.11, 0.1, 7),
      materials.skin,
      [0, 0.02, 0]
    )
  );

  // Chunky low-poly head
  headGroup.add(
    makeMesh(
      new THREE.BoxGeometry(0.28, 0.3, 0.28),
      materials.skin,
      [0, 0.19, 0]
    )
  );

  // Rugged jawline / beard
  headGroup.add(
    makeMesh(
      new THREE.BoxGeometry(0.29, 0.11, 0.26),
      materials.beard,
      [0, 0.085, 0.02]
    )
  );
  headGroup.add(
    makeMesh(
      new THREE.BoxGeometry(0.16, 0.07, 0.06),
      materials.beard,
      [0, 0.06, 0.14]
    )
  );

  // Chunky nose
  headGroup.add(
    makeMesh(
      new THREE.BoxGeometry(0.055, 0.075, 0.065),
      materials.skin,
      [0, 0.18, 0.155],
      [-0.12, 0, 0]
    )
  );

  // Intense eyes + heavy ranger brows
  for (const s of [-1, 1]) {
    headGroup.add(
      makeMesh(
        new THREE.BoxGeometry(0.058, 0.04, 0.03),
        materials.eyeDark,
        [s * 0.068, 0.215, 0.138]
      )
    );
    headGroup.add(
      makeMesh(
        new THREE.BoxGeometry(0.022, 0.022, 0.02),
        materials.eyeGlint,
        [s * 0.068, 0.218, 0.148]
      )
    );
    // Furrowed brow
    headGroup.add(
      makeMesh(
        new THREE.BoxGeometry(0.082, 0.028, 0.045),
        materials.beard,
        [s * 0.07, 0.25, 0.145],
        [0, 0, -s * 0.12]
      )
    );
  }

  // Wide-brim weathered ranger trail hat (#6b4c30)
  // Positioned so top of crown reaches world y ≈ 2.20
  const hatGroup = new THREE.Group();
  hatGroup.position.set(0, 0.33, 0.0); // world y = 1.93
  hatGroup.rotation.set(-0.08, 0.05, 0.06); // jaunty ranger tilt
  headGroup.add(hatGroup);

  // Main wide faceted brim
  hatGroup.add(
    makeMesh(
      new THREE.CylinderGeometry(0.42, 0.45, 0.04, 9),
      materials.hat,
      [0, 0, 0],
      [0, 0, 0],
      [1.06, 1.0, 1.12]
    )
  );
  // Slightly upturned right-side brim flap (classic bush/ranger slouch hat)
  hatGroup.add(
    makeMesh(
      new THREE.BoxGeometry(0.18, 0.035, 0.36),
      materials.hat,
      [-0.36, 0.055, 0.02],
      [0, 0, -0.45]
    )
  );
  // Hatband (dark leather)
  hatGroup.add(
    makeMesh(
      new THREE.CylinderGeometry(0.225, 0.24, 0.06, 8),
      materials.hatBand,
      [0, 0.045, 0]
    )
  );
  // Pinched / weathered ranger crown (reaches local y ≈ +0.26 -> world y ≈ 2.19)
  hatGroup.add(
    makeMesh(
      new THREE.CylinderGeometry(0.155, 0.22, 0.21, 7),
      materials.hat,
      [0, 0.155, 0],
      [0, 0, 0],
      [0.92, 1.0, 1.1]
    )
  );
  // Top crown pinch ridge
  hatGroup.add(
    makeMesh(
      new THREE.BoxGeometry(0.16, 0.055, 0.26),
      materials.hat,
      [0, 0.245, 0]
    )
  );
  // Moss-green forest feather tucked into the hatband
  hatGroup.add(
    makeMesh(
      new THREE.ConeGeometry(0.038, 0.22, 4),
      materials.mossTrim,
      [0.2, 0.18, -0.06],
      [-0.35, 0.2, -0.42],
      [0.5, 1.0, 1.2]
    )
  );

  // =========================================================================
  // 7. BACK GEAR: STYLIZED CURVED COMPOUND BOW + QUIVER WITH ARROWS
  // =========================================================================
  const backGear = new THREE.Group();
  backGear.position.set(0, 0.3, -0.27);
  upperBody.add(backGear);

  // --- Quiver (slung diagonally from right shoulder to left hip) ---
  const quiver = new THREE.Group();
  quiver.position.set(-0.08, 0.02, -0.04);
  quiver.rotation.set(0.12, 0, 0.42);
  backGear.add(quiver);

  // Quiver leather body
  quiver.add(
    makeMesh(
      new THREE.CylinderGeometry(0.085, 0.062, 0.52, 7),
      materials.bandolier,
      [0, 0, 0]
    )
  );
  // Quiver reinforced rim & bottom cap
  quiver.add(
    makeMesh(
      new THREE.CylinderGeometry(0.098, 0.092, 0.06, 7),
      materials.leatherDark,
      [0, 0.25, 0]
    )
  );
  quiver.add(
    makeMesh(
      new THREE.CylinderGeometry(0.068, 0.055, 0.05, 7),
      materials.brass,
      [0, -0.25, 0]
    )
  );

  // 5 protruding arrows with emerald/moss fletching
  const arrowOffsets = [
    [0, 0],
    [0.038, 0.025],
    [-0.035, 0.028],
    [0.024, -0.035],
    [-0.028, -0.03],
  ];
  for (let i = 0; i < arrowOffsets.length; i++) {
    const [ax, az] = arrowOffsets[i];
    const arrowLen = 0.2 + (i % 2) * 0.03;
    quiver.add(
      makeMesh(
        new THREE.CylinderGeometry(0.009, 0.009, arrowLen, 5),
        materials.arrowShaft,
        [ax, 0.28 + arrowLen * 0.45, az]
      )
    );
    // Fletching vanes
    quiver.add(
      makeMesh(
        new THREE.BoxGeometry(0.042, 0.065, 0.01),
        i % 2 === 0 ? materials.mossTrim : materials.poncho,
        [ax, 0.28 + arrowLen * 0.85, az],
        [0, i * 0.7, 0]
      )
    );
  }

  // --- Stylized Curved Compound Bow (slung diagonally opposite the quiver) ---
  const bow = new THREE.Group();
  bow.position.set(0.06, 0.06, -0.11);
  bow.rotation.set(0.08, 0.12, -0.52);
  backGear.add(bow);

  // Sculpted central riser / grip
  bow.add(
    makeMesh(
      new THREE.BoxGeometry(0.055, 0.34, 0.07),
      materials.bowRiser,
      [0, 0, 0]
    )
  );
  // Sight/stabilizer accent on riser
  bow.add(
    makeMesh(
      new THREE.BoxGeometry(0.035, 0.05, 0.095),
      materials.brass,
      [0, 0.05, -0.05]
    )
  );

  // Upper & lower curved/angled compound limbs + cam pulleys
  for (const dir of [-1, 1]) {
    // Inner limb segment
    bow.add(
      makeMesh(
        new THREE.BoxGeometry(0.045, 0.26, 0.055),
        materials.bowWood,
        [0, dir * 0.27, 0.05],
        [dir * 0.38, 0, 0]
      )
    );
    // Outer recurve limb tip
    bow.add(
      makeMesh(
        new THREE.BoxGeometry(0.038, 0.22, 0.045),
        materials.bowWood,
        [0, dir * 0.45, 0.17],
        [dir * 0.72, 0, 0]
      )
    );
    // Bone/moss accent band on limb
    bow.add(
      makeMesh(
        new THREE.BoxGeometry(0.052, 0.045, 0.062),
        materials.mossTrim,
        [0, dir * 0.35, 0.1],
        [dir * 0.52, 0, 0]
      )
    );
    // Eccentric compound cam pulley at limb tip
    bow.add(
      makeMesh(
        new THREE.CylinderGeometry(0.048, 0.048, 0.03, 7),
        materials.steel,
        [0, dir * 0.53, 0.25],
        [0, 0, Math.PI / 2]
      )
    );
    bow.add(
      makeMesh(
        new THREE.CylinderGeometry(0.02, 0.02, 0.042, 6),
        materials.brass,
        [0, dir * 0.53, 0.25],
        [0, 0, Math.PI / 2]
      )
    );
  }

  // Taut bowstring spanning between the two cams
  bow.add(
    makeMesh(
      new THREE.CylinderGeometry(0.006, 0.006, 1.06, 5),
      materials.bowString,
      [0, 0, 0.26]
    )
  );

  // =========================================================================
  // 8. MAGICKA 2-STYLE VFX: EMERALD TRACKER PULSE RING (y = 0.04) + 6 FLOATING SPORE/LEAF DIAMONDS
  // =========================================================================
  const vfxGroup = new THREE.Group();
  group.add(vfxGroup);

  // Ground emerald tracker pulse ring at y = 0.04
  const ringGroup = new THREE.Group();
  ringGroup.position.set(0, 0.04, 0);
  vfxGroup.add(ringGroup);

  // Primary glowing emerald ring
  const outerRing = makeMesh(
    new THREE.RingGeometry(0.62, 0.72, 24),
    materials.emeraldGlow,
    [0, 0, 0],
    [-Math.PI / 2, 0, 0]
  );
  ringGroup.add(outerRing);

  // Secondary subtle inner tracker ring
  const innerRing = makeMesh(
    new THREE.RingGeometry(0.45, 0.49, 20),
    materials.emeraldRingSubtle,
    [0, 0.003, 0],
    [-Math.PI / 2, 0, 0]
  );
  ringGroup.add(innerRing);

  // 4 compass tracker chevrons/ticks on the ground ring
  const tickGroup = new THREE.Group();
  ringGroup.add(tickGroup);
  for (let i = 0; i < 4; i++) {
    const angle = (i * Math.PI) / 2;
    const tick = makeMesh(
      new THREE.ConeGeometry(0.055, 0.13, 4),
      materials.emeraldGlow,
      [Math.sin(angle) * 0.78, 0.005, Math.cos(angle) * 0.78],
      [Math.PI / 2, 0, -angle],
      [1.0, 1.0, 0.2]
    );
    tickGroup.add(tick);
  }

  // 6 floating emerald spore/leaf diamonds drifting upward around the character
  const spores = [];
  const sporeGeo = new THREE.OctahedronGeometry(0.055, 0);

  for (let i = 0; i < 6; i++) {
    const sporeMesh = makeMesh(
      sporeGeo,
      materials.emeraldSpore,
      [0, 0.3, 0],
      [0, 0, 0],
      [0.75, 1.45, 0.45] // elongated leaf/spore diamond silhouette
    );
    vfxGroup.add(sporeMesh);

    spores.push({
      mesh: sporeMesh,
      phase: i / 6,
      angleOffset: (i * Math.PI * 2) / 6 + 0.35,
      radius: 0.56 + (i % 3) * 0.11,
      speed: 0.22 + (i % 2) * 0.06,
      spinSpeed: 1.6 + (i % 3) * 0.55,
      wobbleFreq: 1.5 + i * 0.35,
    });
  }

  // =========================================================================
  // 9. ARTICULATION METADATA & FLUID IDLE ANIMATION LOOP: update(t)
  // =========================================================================
  upperBody.name = 'torso';
  upperBody.userData.restPos = { x: upperBody.position.x, y: upperBody.position.y, z: upperBody.position.z };
  upperBody.userData.restRot = { x: 0, y: 0, z: 0 };

  headGroup.name = 'head';
  headGroup.userData.restPos = { x: headGroup.position.x, y: headGroup.position.y, z: headGroup.position.z };
  headGroup.userData.restRot = { x: 0, y: 0, z: 0 };

  ponchoGroup.name = 'poncho';
  ponchoGroup.userData.restRot = { x: 0, y: 0, z: 0 };

  frontFlap.name = 'ponchoFront';
  frontFlap.userData.restRot = { x: 0, y: 0, z: 0 };

  backFlap.name = 'ponchoBack';
  backFlap.userData.restRot = { x: 0, y: 0, z: 0 };

  talisman.name = 'talisman';
  talisman.userData.restRot = { x: 0, y: 0, z: 0 };

  backGear.name = 'backGear';
  backGear.userData.restRot = { x: 0, y: 0, z: 0 };

  // Expose articulated limb pivots for external locomotion/combat animators (fluid-animator.js)
  group.userData.limbs = {
    torso: upperBody,
    head: headGroup,
    leftArm,
    rightArm,
    leftLeg,
    rightLeg,
    poncho: ponchoGroup,
    ponchoFront: frontFlap,
    ponchoBack: backFlap,
    talisman,
    backGear,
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

  function update(t) {
    const time = typeof t === 'number' && Number.isFinite(t) ? t : 0;

    // Multi-harmonic chest breathing (calm, grounded woodsman cadence)
    const breathPrimary = Math.sin(time * 1.75);
    const breathHarmonic = Math.sin(time * 3.5 + 0.7) * 0.22;
    const breathSlow = Math.sin(time * 0.52) * 0.14;
    const breath = breathPrimary * 0.78 + breathHarmonic + breathSlow;
    const bob = Math.sin(time * 1.75 - 0.35) * 0.8 + Math.sin(time * 3.5 - 0.05) * 0.2;

    // Gentle weight shift & torso twist (keeps boots grounded cleanly at y = 0)
    const weightShift = Math.sin(time * 0.64) * 0.75 + Math.sin(time * 1.28 + 1.0) * 0.25;
    const torsoTwist = Math.sin(time * 0.46 + 0.5) * 0.024 + Math.sin(time * 1.02 - 0.4) * 0.008;

    upperBody.position.x = baseUpperX + weightShift * 0.012;
    upperBody.position.y = baseUpperY + bob * 0.018;
    upperBody.rotation.set(
      -breath * 0.013 + Math.sin(time * 0.92) * 0.005,
      torsoTwist,
      weightShift * 0.018
    );
    torsoMesh.scale.set(
      1.15 + breath * 0.019,
      1.0 + breath * 0.013,
      0.78 + breath * 0.019
    );

    // Keep legs grounded cleanly at rest pose during idle (fluid-animator drives stride)
    leftLeg.rotation.set(leftLegRest.x, leftLegRest.y, leftLegRest.z);
    rightLeg.rotation.set(rightLegRest.x, rightLegRest.y, rightLegRest.z);

    // Smooth forest breeze ripple across poncho mantle & trailing flaps
    const breeze = Math.sin(time * 1.35) * 0.68 + Math.sin(time * 2.85 + 0.9) * 0.32;
    ponchoGroup.rotation.set(
      breeze * 0.03 + breath * 0.012,
      Math.sin(time * 0.95 + 0.4) * 0.018,
      Math.cos(time * 1.1) * 0.022 - weightShift * 0.015
    );
    frontFlap.rotation.set(
      Math.sin(time * 1.75 + 0.55) * 0.052 + Math.sin(time * 3.25 + 1.2) * 0.018,
      0,
      Math.sin(time * 1.25 + 0.3) * 0.025
    );
    backFlap.rotation.set(
      Math.sin(time * 1.62 - 0.45) * 0.064 + Math.sin(time * 3.1 - 0.9) * 0.022,
      0,
      Math.sin(time * 1.18 - 0.6) * 0.03
    );

    // Delicate hanging bone talisman pendulum sway & back gear inertia
    talisman.rotation.set(
      Math.sin(time * 1.75 - 0.5) * 0.045 + breeze * 0.025,
      Math.sin(time * 1.15) * 0.035,
      -weightShift * 0.055 + Math.sin(time * 2.25 + 0.4) * 0.04
    );
    backGear.rotation.set(
      Math.sin(time * 1.75 - 0.7) * 0.014,
      0,
      -weightShift * 0.016
    );

    // Fluid arm idle sway with phase-lagged elbow flex
    const armSwing = Math.sin(time * 1.35) * 0.75 + Math.sin(time * 0.64 + 0.7) * 0.25;
    const elbowLag = Math.sin(time * 1.35 - 0.45);
    rightArm.rotation.set(
      rightArmRest.x + armSwing * 0.052,
      rightArmRest.y + weightShift * 0.016,
      rightArmRest.z + breath * 0.02 - weightShift * 0.01
    );
    leftArm.rotation.set(
      leftArmRest.x - armSwing * 0.052,
      leftArmRest.y + weightShift * 0.016,
      leftArmRest.z - breath * 0.02 - weightShift * 0.01
    );
    rightForearm.rotation.set(
      rightForearmRest.x - elbowLag * 0.038,
      rightForearmRest.y,
      rightForearmRest.z
    );
    leftForearm.rotation.set(
      leftForearmRest.x + elbowLag * 0.038,
      leftForearmRest.y,
      leftForearmRest.z
    );

    // Subtle alert ranger head glance & counter-balance tilt
    headGroup.position.y = baseHeadY + breath * 0.006;
    headGroup.rotation.set(
      Math.sin(time * 0.95 + 0.4) * 0.022 - breath * 0.01,
      Math.sin(time * 0.58) * 0.082 + Math.sin(time * 1.31 + 0.8) * 0.024,
      -weightShift * 0.016 + Math.sin(time * 0.74 + 1.6) * 0.013
    );

    // Smooth multi-harmonic emerald tracker rune aura pulse
    const auraWave = Math.sin(time * 2.15) * 0.7 + Math.sin(time * 4.3 + 0.8) * 0.3;
    ringGroup.rotation.y = time * 0.44;
    tickGroup.rotation.y = -time * 0.86;
    const pulse = 1.0 + auraWave * 0.045;
    ringGroup.scale.set(pulse, 1.0, pulse);
    materials.emeraldGlow.emissiveIntensity = 1.25 + auraWave * 0.38;
    materials.emeraldRingSubtle.opacity = 0.46 + auraWave * 0.12;
    materials.mossTrim.emissiveIntensity = 0.2 + (0.5 + 0.5 * auraWave) * 0.14;

    // 6 rising emerald spore/leaf diamonds
    for (let i = 0; i < spores.length; i++) {
      const s = spores[i];
      const u = (((time * s.speed + s.phase) % 1) + 1) % 1; // [0, 1)
      const env = Math.sin(u * Math.PI); // smooth fade in/out at bottom & top
      const angle = s.angleOffset + time * 0.48 + Math.sin(time * s.wobbleFreq + s.phase * 6.28) * 0.22;
      const r = s.radius + Math.sin(u * Math.PI * 2) * 0.06;

      s.mesh.position.set(
        Math.cos(angle) * r,
        0.12 + u * 2.02,
        Math.sin(angle) * r
      );
      s.mesh.rotation.set(
        time * s.spinSpeed * 0.6,
        time * s.spinSpeed,
        Math.sin(time * s.wobbleFreq) * 0.4
      );

      const sc = 0.15 + env * 0.95;
      s.mesh.scale.set(0.75 * sc, 1.45 * sc, 0.45 * sc);
    }
  }

  // Initialize pose at t = 0
  update(0);

  return { group, update };
}
