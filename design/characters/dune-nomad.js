/**
 * Zara Al-Rimal — Sunscorch Desert Oasis Scout
 * Stylized low-poly 3D Three.js character model (RuneScape & Magicka 2 chunky isometric proportions).
 *
 * Contract:
 *   - Zero imports
 *   - export function createCharacter(THREE) -> { group, update(t) }
 *   - Feet resting cleanly at y = 0, total height ~2.2 units, facing +Z
 *   - All meshes use THREE.MeshStandardMaterial with flatShading: true, castShadow = true, receiveShadow = true
 */

export function createCharacter(THREE) {
  const group = new THREE.Group();
  group.name = 'ZaraAlRimal_DuneNomad';

  // --- Shared Stylized Flat-Shaded Materials ---
  const mat = (color, opts = {}) =>
    new THREE.MeshStandardMaterial({
      color,
      flatShading: true,
      roughness: opts.roughness ?? 0.82,
      metalness: opts.metalness ?? 0.06,
      emissive: opts.emissive ?? 0x000000,
      emissiveIntensity: opts.emissiveIntensity ?? 0,
      transparent: opts.transparent ?? false,
      opacity: opts.opacity ?? 1,
      side: opts.side ?? THREE.FrontSide,
    });

  const materials = {
    linen: mat(0xf3e0c2, { roughness: 0.9 }),
    linenShade: mat(0xdec59e, { roughness: 0.92 }),
    vest: mat(0x92400e, { roughness: 0.78 }),
    vestDark: mat(0x6b2c08, { roughness: 0.82 }),
    leather: mat(0x52250b, { roughness: 0.75 }),
    bootSole: mat(0x2b1407, { roughness: 0.9 }),
    bootWrap: mat(0xc9a87c, { roughness: 0.88 }),
    ochre: mat(0xd97706, { roughness: 0.85 }),
    ochreDeep: mat(0xb45309, { roughness: 0.86 }),
    agal: mat(0x2d1608, { roughness: 0.85 }),
    brass: mat(0xf59e0b, { roughness: 0.32, metalness: 0.76 }),
    brassDark: mat(0xb45309, { roughness: 0.4, metalness: 0.68 }),
    steel: mat(0xdbe4ee, { roughness: 0.25, metalness: 0.82 }),
    steelEdge: mat(0xf1f5f9, { roughness: 0.2, metalness: 0.88 }),
    skin: mat(0xb9784a, { roughness: 0.76 }),
    kohl: mat(0x1c120c, { roughness: 0.8 }),
    eyeGlow: mat(0xfbbf24, {
      roughness: 0.3,
      metalness: 0.2,
      emissive: 0xf59e0b,
      emissiveIntensity: 0.65,
    }),
    canteenBody: mat(0x8a4b20, { roughness: 0.72 }),
    canteenCork: mat(0xc89f68, { roughness: 0.9 }),
    vfxRing: mat(0xf59e0b, {
      roughness: 0.3,
      metalness: 0.2,
      emissive: 0xf59e0b,
      emissiveIntensity: 1.45,
      transparent: true,
      opacity: 0.88,
    }),
    vfxRingInner: mat(0xfbbf24, {
      roughness: 0.3,
      metalness: 0.15,
      emissive: 0xf59e0b,
      emissiveIntensity: 1.2,
      transparent: true,
      opacity: 0.72,
    }),
    vfxMote: mat(0xfde68a, {
      roughness: 0.25,
      metalness: 0.1,
      emissive: 0xf59e0b,
      emissiveIntensity: 1.35,
      transparent: true,
      opacity: 0.86,
    }),
  };

  const makeMesh = (geo, material, pos = null, rot = null, scale = null) => {
    const mesh = new THREE.Mesh(geo, material);
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    if (pos) mesh.position.set(pos[0], pos[1], pos[2]);
    if (rot) mesh.rotation.set(rot[0], rot[1], rot[2]);
    if (scale) mesh.scale.set(scale[0], scale[1], scale[2]);
    return mesh;
  };

  // =========================================================================
  // 1. LEGS & WRAPPED DESERT BOOTS (feet planted cleanly at y = 0.00)
  // =========================================================================
  const legsGroup = new THREE.Group();
  group.add(legsGroup);

  const hipY = 0.82;

  function buildDesertBootLeg(side) {
    // side: +1 = left (+X), -1 = right (-X)
    const leg = new THREE.Group();
    leg.name = side === 1 ? 'leftLeg' : 'rightLeg';
    leg.position.set(side * 0.175, hipY, 0);

    // Offset child keeps hip pivot at y = hipY while boots rest cleanly at y = 0.00
    const legMeshGroup = new THREE.Group();
    legMeshGroup.position.set(0, -hipY, 0);
    leg.add(legMeshGroup);

    // Chunky boot sole: height 0.06, centered at y = 0.03 -> bottom rests at y = 0.00
    const sole = makeMesh(
      new THREE.BoxGeometry(0.21, 0.06, 0.31),
      materials.bootSole,
      [0, 0.03, 0.045]
    );
    legMeshGroup.add(sole);

    // Foot vamp / upper leather boot
    const vamp = makeMesh(
      new THREE.BoxGeometry(0.19, 0.11, 0.26),
      materials.leather,
      [0, 0.11, 0.035]
    );
    legMeshGroup.add(vamp);

    // Slightly upturned desert toe cap
    const toeCap = makeMesh(
      new THREE.ConeGeometry(0.105, 0.14, 5),
      materials.vestDark,
      [0, 0.105, 0.195],
      [Math.PI * 0.42, 0, 0],
      [1.05, 1.0, 0.72]
    );
    legMeshGroup.add(toeCap);

    // Wrapped shin / boot shaft
    const shin = makeMesh(
      new THREE.CylinderGeometry(0.11, 0.125, 0.34, 7),
      materials.leather,
      [0, 0.29, 0]
    );
    legMeshGroup.add(shin);

    // Crisscrossed linen-sand desert leg wraps
    for (let i = 0; i < 4; i++) {
      const wrapY = 0.18 + i * 0.072;
      const tilt = (i % 2 === 0 ? 1 : -1) * 0.14 * side;
      const wrap = makeMesh(
        new THREE.TorusGeometry(0.118 - i * 0.003, 0.022, 5, 8),
        i % 2 === 0 ? materials.bootWrap : materials.linenShade,
        [0, wrapY, 0],
        [Math.PI / 2 + tilt, 0, side * 0.08]
      );
      legMeshGroup.add(wrap);
    }

    // Boot cuff with brass buckle accent
    const cuff = makeMesh(
      new THREE.CylinderGeometry(0.135, 0.122, 0.075, 7),
      materials.vest,
      [0, 0.47, 0]
    );
    legMeshGroup.add(cuff);

    const cuffStud = makeMesh(
      new THREE.BoxGeometry(0.04, 0.04, 0.03),
      materials.brass,
      [side * 0.115, 0.47, 0.06]
    );
    legMeshGroup.add(cuffStud);

    // Baggy desert linen harem trouser thigh
    const thigh = makeMesh(
      new THREE.CylinderGeometry(0.155, 0.135, 0.36, 7),
      materials.linenShade,
      [0, 0.66, 0],
      [0, 0, 0],
      [1.06, 1, 1.04]
    );
    legMeshGroup.add(thigh);

    return leg;
  }

  const leftLeg = buildDesertBootLeg(1);
  const rightLeg = buildDesertBootLeg(-1);
  legsGroup.add(leftLeg);
  legsGroup.add(rightLeg);

  // =========================================================================
  // 2. UPPER BODY ROOT (breathes & sways smoothly while feet stay grounded)
  // =========================================================================
  const upperBody = new THREE.Group();
  upperBody.position.set(0, 0.82, 0);
  group.add(upperBody);

  // --- Flowing Linen Tunic Skirt & Tabards (#f3e0c2) ---
  const tunicSkirt = makeMesh(
    new THREE.CylinderGeometry(0.285, 0.39, 0.42, 8),
    materials.linen,
    [0, -0.02, 0],
    [0, Math.PI / 8, 0],
    [1.08, 1, 0.88]
  );
  upperBody.add(tunicSkirt);

  // Ochre decorative hem band around lower tunic
  const tunicHem = makeMesh(
    new THREE.CylinderGeometry(0.382, 0.398, 0.055, 8),
    materials.ochre,
    [0, -0.21, 0],
    [0, Math.PI / 8, 0],
    [1.085, 1, 0.885]
  );
  upperBody.add(tunicHem);

  // Front & back flowing tunic loincloth panels (articulated at hip edge for desert breeze flutter)
  const frontTabardPivot = new THREE.Group();
  frontTabardPivot.position.set(0, 0.04, 0.24);
  upperBody.add(frontTabardPivot);
  const frontTabardOffset = new THREE.Group();
  frontTabardOffset.position.set(0, -0.04, -0.24);
  frontTabardPivot.add(frontTabardOffset);

  const frontPanel = makeMesh(
    new THREE.BoxGeometry(0.24, 0.44, 0.05),
    materials.linen,
    [0, -0.16, 0.285],
    [-0.14, 0, 0]
  );
  frontTabardOffset.add(frontPanel);

  const frontPanelTrim = makeMesh(
    new THREE.BoxGeometry(0.255, 0.055, 0.058),
    materials.ochreDeep,
    [0, -0.355, 0.315],
    [-0.14, 0, 0]
  );
  frontTabardOffset.add(frontPanelTrim);

  const backTabardPivot = new THREE.Group();
  backTabardPivot.position.set(0, 0.04, -0.24);
  upperBody.add(backTabardPivot);
  const backTabardOffset = new THREE.Group();
  backTabardOffset.position.set(0, -0.04, 0.24);
  backTabardPivot.add(backTabardOffset);

  const backPanel = makeMesh(
    new THREE.BoxGeometry(0.28, 0.46, 0.05),
    materials.linen,
    [0, -0.17, -0.285],
    [0.16, 0, 0]
  );
  backTabardOffset.add(backPanel);

  const backPanelTrim = makeMesh(
    new THREE.BoxGeometry(0.295, 0.055, 0.058),
    materials.ochreDeep,
    [0, -0.375, -0.32],
    [0.16, 0, 0]
  );
  backTabardOffset.add(backPanelTrim);

  // --- Torso Group (chest, tunic, vest, shoulders, arms, head, blades) ---
  const torsoGroup = new THREE.Group();
  torsoGroup.position.set(0, 0.14, 0); // world y = 0.96
  upperBody.add(torsoGroup);

  // Inner linen tunic torso (#f3e0c2)
  const tunicTorso = makeMesh(
    new THREE.CylinderGeometry(0.325, 0.265, 0.56, 8),
    materials.linen,
    [0, 0.28, 0],
    [0, Math.PI / 8, 0],
    [1.08, 1, 0.82]
  );
  torsoGroup.add(tunicTorso);

  // --- Sleeveless Terracotta / Leather Sandstone Vest (#92400e) ---
  // Back & sides of vest
  const vestBack = makeMesh(
    new THREE.CylinderGeometry(0.345, 0.288, 0.50, 8, 1, false, Math.PI * 0.65, Math.PI * 1.7),
    materials.vest,
    [0, 0.29, -0.015],
    [0, Math.PI / 8, 0],
    [1.08, 1, 0.84]
  );
  torsoGroup.add(vestBack);

  // Left & Right front vest lapels (leaving open V-neck showing #f3e0c2 tunic)
  for (const side of [-1, 1]) {
    const lapel = makeMesh(
      new THREE.BoxGeometry(0.19, 0.49, 0.13),
      materials.vest,
      [side * 0.18, 0.285, 0.185],
      [0, -side * 0.22, -side * 0.06]
    );
    torsoGroup.add(lapel);

    // Stitched dark-leather trim along vest front edge
    const lapelTrim = makeMesh(
      new THREE.BoxGeometry(0.036, 0.495, 0.14),
      materials.vestDark,
      [side * 0.095, 0.285, 0.205],
      [0, -side * 0.22, -side * 0.06]
    );
    torsoGroup.add(lapelTrim);

    // Layered sandstone-leather shoulder cap / pauldron
    const shoulderCap = makeMesh(
      new THREE.CylinderGeometry(0.14, 0.19, 0.11, 6),
      materials.vest,
      [side * 0.34, 0.515, 0],
      [0, 0, -side * 0.42],
      [1.05, 1, 0.92]
    );
    torsoGroup.add(shoulderCap);

    // Brass shoulder rivet
    const rivet = makeMesh(
      new THREE.OctahedronGeometry(0.032, 0),
      materials.brass,
      [side * 0.37, 0.545, 0.09]
    );
    torsoGroup.add(rivet);
  }

  // Brass chest clasp strap connecting the vest lapels
  const chestStrap = makeMesh(
    new THREE.BoxGeometry(0.24, 0.055, 0.045),
    materials.leather,
    [0, 0.30, 0.26]
  );
  torsoGroup.add(chestStrap);

  const chestClasp = makeMesh(
    new THREE.OctahedronGeometry(0.048, 0),
    materials.brass,
    [0, 0.30, 0.285],
    [0, 0, Math.PI / 4],
    [1.1, 0.9, 0.55]
  );
  torsoGroup.add(chestClasp);

  // =========================================================================
  // 3. BRASS-STUDDED UTILITY BELT WITH TWIN CANTEENS
  // =========================================================================
  const beltGroup = new THREE.Group();
  beltGroup.position.set(0, 0.03, 0); // world y ~ 0.99
  torsoGroup.add(beltGroup);

  const beltBand = makeMesh(
    new THREE.CylinderGeometry(0.308, 0.318, 0.135, 10),
    materials.leather,
    [0, 0, 0],
    [0, 0, 0],
    [1.1, 1, 0.88]
  );
  beltGroup.add(beltBand);

  // Ornate brass center buckle
  const buckleFrame = makeMesh(
    new THREE.BoxGeometry(0.14, 0.145, 0.055),
    materials.brass,
    [0, 0, 0.275]
  );
  beltGroup.add(buckleFrame);

  const buckleCenter = makeMesh(
    new THREE.BoxGeometry(0.075, 0.08, 0.062),
    materials.vestDark,
    [0, 0, 0.278]
  );
  beltGroup.add(buckleCenter);

  const buckleProng = makeMesh(
    new THREE.BoxGeometry(0.025, 0.09, 0.07),
    materials.brass,
    [0, 0, 0.282]
  );
  beltGroup.add(buckleProng);

  // 10 brass studs spaced around the utility belt
  const studCount = 10;
  for (let i = 0; i < studCount; i++) {
    const angle = (i / studCount) * Math.PI * 2;
    // Skip front buckle overlap
    if (Math.abs(Math.sin(angle)) < 0.25 && Math.cos(angle) > 0.85) continue;
    const sx = Math.sin(angle) * 0.342;
    const sz = Math.cos(angle) * 0.276;
    const stud = makeMesh(
      new THREE.OctahedronGeometry(0.026, 0),
      materials.brass,
      [sx, 0, sz]
    );
    beltGroup.add(stud);
  }

  // Twin Canteens strapped at left and right hips
  function buildCanteen(side) {
    const canteen = new THREE.Group();
    canteen.position.set(side * 0.365, -0.115, 0.07);
    canteen.rotation.set(0.08, side * 0.25, -side * 0.16);

    // Flattened round desert water flask
    const flask = makeMesh(
      new THREE.CylinderGeometry(0.105, 0.105, 0.09, 8),
      materials.canteenBody,
      [0, 0, 0],
      [0, 0, Math.PI / 2],
      [1, 1, 1.05]
    );
    canteen.add(flask);

    // Crossed leather canteen harness straps
    const strapA = makeMesh(
      new THREE.TorusGeometry(0.106, 0.015, 4, 8),
      materials.leather,
      [0, 0, 0],
      [0, Math.PI / 2, 0]
    );
    canteen.add(strapA);

    const strapB = makeMesh(
      new THREE.BoxGeometry(0.10, 0.032, 0.22),
      materials.leather,
      [0, 0, 0]
    );
    canteen.add(strapB);

    // Brass collar & cork stopper spout
    const spout = makeMesh(
      new THREE.CylinderGeometry(0.026, 0.032, 0.055, 6),
      materials.brass,
      [0, 0.115, 0]
    );
    canteen.add(spout);

    const cork = makeMesh(
      new THREE.CylinderGeometry(0.022, 0.02, 0.038, 6),
      materials.canteenCork,
      [0, 0.155, 0]
    );
    canteen.add(cork);

    // Brass hanger ring linking to utility belt
    const hanger = makeMesh(
      new THREE.TorusGeometry(0.032, 0.009, 4, 6),
      materials.brass,
      [-side * 0.02, 0.125, -0.02],
      [0, Math.PI / 2, 0]
    );
    canteen.add(hanger);

    return canteen;
  }

  const leftCanteen = buildCanteen(1);
  const rightCanteen = buildCanteen(-1);
  beltGroup.add(leftCanteen);
  beltGroup.add(rightCanteen);

  // Small desert scout pouch at front-left waist
  const pouch = makeMesh(
    new THREE.BoxGeometry(0.11, 0.12, 0.075),
    materials.vestDark,
    [0.21, -0.09, 0.24],
    [0.05, 0.35, 0]
  );
  beltGroup.add(pouch);

  const pouchClasp = makeMesh(
    new THREE.BoxGeometry(0.032, 0.032, 0.025),
    materials.brass,
    [0.22, -0.085, 0.28],
    [0.05, 0.35, 0]
  );
  beltGroup.add(pouchClasp);

  // =========================================================================
  // 4. ARMS, LINEN SLEEVES & LEATHER BRACERS
  // =========================================================================
  function buildArm(side) {
    const armPivot = new THREE.Group();
    armPivot.position.set(side * 0.40, 0.48, 0.01); // world y ~ 1.44

    // Rolled linen tunic upper sleeve
    const upperSleeve = makeMesh(
      new THREE.CylinderGeometry(0.115, 0.10, 0.22, 7),
      materials.linen,
      [0, -0.09, 0]
    );
    armPivot.add(upperSleeve);

    const sleeveRoll = makeMesh(
      new THREE.TorusGeometry(0.098, 0.024, 5, 7),
      materials.linenShade,
      [0, -0.19, 0],
      [Math.PI / 2, 0, 0]
    );
    armPivot.add(sleeveRoll);

    // Sun-bronzed upper forearm
    const elbow = makeMesh(
      new THREE.CylinderGeometry(0.085, 0.078, 0.12, 6),
      materials.skin,
      [0, -0.24, 0.015],
      [-0.18, 0, 0]
    );
    armPivot.add(elbow);

    // Terracotta leather scout bracer with brass bands
    const bracer = makeMesh(
      new THREE.CylinderGeometry(0.092, 0.082, 0.20, 7),
      materials.vest,
      [0, -0.37, 0.05],
      [-0.26, 0, 0]
    );
    armPivot.add(bracer);

    const bracerBand = makeMesh(
      new THREE.CylinderGeometry(0.096, 0.094, 0.032, 7),
      materials.brass,
      [0, -0.31, 0.035],
      [-0.26, 0, 0]
    );
    armPivot.add(bracerBand);

    const bracerBandLow = makeMesh(
      new THREE.CylinderGeometry(0.087, 0.085, 0.028, 7),
      materials.brassDark,
      [0, -0.44, 0.07],
      [-0.26, 0, 0]
    );
    armPivot.add(bracerBandLow);

    // Chunky stylized hand + thumb
    const hand = makeMesh(
      new THREE.BoxGeometry(0.11, 0.125, 0.105),
      materials.skin,
      [0, -0.525, 0.095],
      [-0.22, 0, 0]
    );
    armPivot.add(hand);

    const thumb = makeMesh(
      new THREE.BoxGeometry(0.048, 0.075, 0.055),
      materials.skin,
      [-side * 0.06, -0.515, 0.135],
      [-0.2, 0, side * 0.35]
    );
    armPivot.add(thumb);

    armPivot.rotation.set(0.08, 0, side * 0.14);
    return armPivot;
  }

  const leftArm = buildArm(1);
  const rightArm = buildArm(-1);
  torsoGroup.add(leftArm);
  torsoGroup.add(rightArm);

  // =========================================================================
  // 5. TWIN CURVED DESERT BLADES STRAPPED AT THE BACK / WAIST
  // =========================================================================
  const bladesGroup = new THREE.Group();
  bladesGroup.position.set(0, 0.24, -0.275);
  torsoGroup.add(bladesGroup);

  function buildCurvedDesertBlade(side) {
    // Crossed in an X behind Zara's back & waist
    const bladeRoot = new THREE.Group();
    bladeRoot.position.set(side * 0.04, 0.02, -0.02 * (side > 0 ? 1 : -1));
    bladeRoot.rotation.set(0.06, 0, -side * 0.62);

    // Leather & brass scabbard sheath (lower half strapped across back/waist)
    const scabbardLower = makeMesh(
      new THREE.BoxGeometry(0.085, 0.42, 0.048),
      materials.vestDark,
      [0, -0.18, 0]
    );
    bladeRoot.add(scabbardLower);

    const scabbardCurve = makeMesh(
      new THREE.BoxGeometry(0.078, 0.24, 0.044),
      materials.vestDark,
      [side * 0.045, -0.46, 0],
      [0, 0, side * 0.36]
    );
    bladeRoot.add(scabbardCurve);

    // Brass scabbard chape (tip) & throat band
    const scabbardTip = makeMesh(
      new THREE.ConeGeometry(0.045, 0.11, 4),
      materials.brass,
      [side * 0.105, -0.595, 0],
      [0, 0, Math.PI + side * 0.48]
    );
    bladeRoot.add(scabbardTip);

    const scabbardThroat = makeMesh(
      new THREE.BoxGeometry(0.098, 0.05, 0.058),
      materials.brass,
      [0, 0.025, 0]
    );
    bladeRoot.add(scabbardThroat);

    // Exposed curved scimitar steel section (slightly proud above scabbard for heroic silhouette)
    const bladeBase = makeMesh(
      new THREE.BoxGeometry(0.068, 0.16, 0.022),
      materials.steel,
      [0, 0.11, 0]
    );
    bladeRoot.add(bladeBase);

    // Curved steel fuller/edge gleam
    const bladeEdge = makeMesh(
      new THREE.BoxGeometry(0.024, 0.16, 0.026),
      materials.steelEdge,
      [side * 0.032, 0.11, 0]
    );
    bladeRoot.add(bladeEdge);

    // Crescent brass crossguard
    const guardCenter = makeMesh(
      new THREE.BoxGeometry(0.20, 0.042, 0.052),
      materials.brass,
      [0, 0.205, 0]
    );
    bladeRoot.add(guardCenter);

    for (const tipDir of [-1, 1]) {
      const guardWing = makeMesh(
        new THREE.ConeGeometry(0.028, 0.08, 4),
        materials.brass,
        [tipDir * 0.115, 0.185, 0],
        [0, 0, -tipDir * 1.15]
      );
      bladeRoot.add(guardWing);
    }

    // Leather-wrapped grip
    const grip = makeMesh(
      new THREE.CylinderGeometry(0.028, 0.032, 0.18, 6),
      materials.leather,
      [0, 0.31, 0]
    );
    bladeRoot.add(grip);

    // Sunstone-brass pommel
    const pommel = makeMesh(
      new THREE.OctahedronGeometry(0.046, 0),
      materials.brass,
      [0, 0.425, 0]
    );
    bladeRoot.add(pommel);

    return bladeRoot;
  }

  bladesGroup.add(buildCurvedDesertBlade(1));
  bladesGroup.add(buildCurvedDesertBlade(-1));

  // Crossed leather baldric strap on back holding the scabbards
  const backStrap = makeMesh(
    new THREE.BoxGeometry(0.32, 0.065, 0.04),
    materials.leather,
    [0, 0.02, 0.025]
  );
  bladesGroup.add(backStrap);

  const backStrapBoss = makeMesh(
    new THREE.OctahedronGeometry(0.045, 0),
    materials.brass,
    [0, 0.02, 0.045],
    [0, 0, Math.PI / 4],
    [1, 1, 0.55]
  );
  bladesGroup.add(backStrapBoss);

  // =========================================================================
  // 6. HEAD, FACE WRAP & DRAPED OCHRE KEFFIYEH (#d97706) + TRAILING SCARF TAIL
  // =========================================================================
  const headGroup = new THREE.Group();
  headGroup.position.set(0, 0.58, 0.01); // world y = 1.54
  torsoGroup.add(headGroup);

  // Neck
  const neck = makeMesh(
    new THREE.CylinderGeometry(0.11, 0.125, 0.12, 7),
    materials.skin,
    [0, 0.04, 0]
  );
  headGroup.add(neck);

  // Stylized chunky head
  const headCore = makeMesh(
    new THREE.DodecahedronGeometry(0.245, 1),
    materials.skin,
    [0, 0.25, 0.02],
    [0, 0, 0],
    [0.98, 1.04, 1.0]
  );
  headGroup.add(headCore);

  // Expressive scout eyes (facing +Z)
  for (const side of [-1, 1]) {
    // Kohl-lined eye frame
    const eyeSocket = makeMesh(
      new THREE.BoxGeometry(0.088, 0.052, 0.032),
      materials.kohl,
      [side * 0.088, 0.285, 0.228],
      [0, side * 0.16, -side * 0.08]
    );
    headGroup.add(eyeSocket);

    // Glowing amber/sunstone iris
    const iris = makeMesh(
      new THREE.BoxGeometry(0.048, 0.034, 0.038),
      materials.eyeGlow,
      [side * 0.086, 0.285, 0.232],
      [0, side * 0.16, -side * 0.08]
    );
    headGroup.add(iris);

    // Determined brow
    const brow = makeMesh(
      new THREE.BoxGeometry(0.095, 0.026, 0.04),
      materials.kohl,
      [side * 0.09, 0.332, 0.235],
      [0, side * 0.15, -side * 0.14]
    );
    headGroup.add(brow);
  }

  // --- Face Wrap / Lower Desert Veil (#d97706) ---
  const faceWrapMain = makeMesh(
    new THREE.CylinderGeometry(0.252, 0.235, 0.18, 8),
    materials.ochre,
    [0, 0.16, 0.035],
    [0.08, Math.PI / 8, 0],
    [1.02, 1, 1.06]
  );
  headGroup.add(faceWrapMain);

  // Angled nose-bridge fold of the face wrap
  const faceWrapFold = makeMesh(
    new THREE.BoxGeometry(0.32, 0.095, 0.14),
    materials.ochreDeep,
    [0, 0.205, 0.185],
    [0.14, 0, 0.06]
  );
  headGroup.add(faceWrapFold);

  // Neck cowl / draped scarf collar resting over shoulders
  const scarfCollar = makeMesh(
    new THREE.TorusGeometry(0.225, 0.082, 6, 10),
    materials.ochre,
    [0, 0.035, 0.01],
    [Math.PI / 2 + 0.12, 0, 0],
    [1.18, 1.02, 0.9]
  );
  headGroup.add(scarfCollar);

  const scarfFrontDrape = makeMesh(
    new THREE.ConeGeometry(0.21, 0.24, 5),
    materials.ochreDeep,
    [0, -0.09, 0.195],
    [Math.PI - 0.18, Math.PI / 5, 0],
    [1.15, 1, 0.45]
  );
  headGroup.add(scarfFrontDrape);

  // --- Draped Ochre Headscarf / Keffiyeh Crown (top reaches world y ~ 2.20) ---
  const keffiyehCrown = makeMesh(
    new THREE.DodecahedronGeometry(0.285, 1),
    materials.ochre,
    [0, 0.375, -0.02],
    [0, 0, 0],
    [1.06, 0.98, 1.1]
  );
  headGroup.add(keffiyehCrown);

  // Forward brow visor fold of keffiyeh
  const keffiyehBrow = makeMesh(
    new THREE.BoxGeometry(0.42, 0.095, 0.18),
    materials.ochreDeep,
    [0, 0.405, 0.175],
    [0.24, 0, 0]
  );
  headGroup.add(keffiyehBrow);

  // Draped side folds framing the face & falling to shoulders (pivoted for breeze flutter)
  const sideDrapePivots = [];
  for (const side of [-1, 1]) {
    const drapePivot = new THREE.Group();
    drapePivot.position.set(side * 0.24, 0.38, -0.03);
    headGroup.add(drapePivot);
    const drapeOffset = new THREE.Group();
    drapeOffset.position.set(-side * 0.24, -0.38, 0.03);
    drapePivot.add(drapeOffset);

    const sideDrape = makeMesh(
      new THREE.BoxGeometry(0.11, 0.38, 0.26),
      materials.ochre,
      [side * 0.255, 0.21, -0.03],
      [0.08, 0, side * 0.14]
    );
    drapeOffset.add(sideDrape);

    const sideTrim = makeMesh(
      new THREE.BoxGeometry(0.035, 0.37, 0.045),
      materials.brass,
      [side * 0.285, 0.20, 0.095],
      [0.08, 0, side * 0.14]
    );
    drapeOffset.add(sideTrim);

    sideDrapePivots.push({ pivot: drapePivot, side });
  }

  // Traditional twisted dark Agal headband cord + gold clasp bands
  const agalLower = makeMesh(
    new THREE.TorusGeometry(0.265, 0.036, 6, 12),
    materials.agal,
    [0, 0.44, -0.005],
    [Math.PI / 2 - 0.12, 0, 0],
    [1.04, 1.08, 1]
  );
  headGroup.add(agalLower);

  const agalUpper = makeMesh(
    new THREE.TorusGeometry(0.248, 0.032, 6, 12),
    materials.agal,
    [0, 0.505, -0.015],
    [Math.PI / 2 - 0.12, 0, 0],
    [1.04, 1.08, 1]
  );
  headGroup.add(agalUpper);

  // Sunstone-gold agal emblem at forehead
  const agalGem = makeMesh(
    new THREE.OctahedronGeometry(0.048, 0),
    materials.brass,
    [0, 0.465, 0.285],
    [0, 0, Math.PI / 4],
    [0.9, 1.15, 0.55]
  );
  headGroup.add(agalGem);

  // --- Articulated Trailing Scarf Tail (billows in desert wind in update(t)) ---
  const scarfTailRoot = new THREE.Group();
  scarfTailRoot.position.set(0.11, 0.06, -0.23);
  headGroup.add(scarfTailRoot);

  const scarfSeg1 = new THREE.Group();
  scarfTailRoot.add(scarfSeg1);
  scarfSeg1.add(
    makeMesh(
      new THREE.BoxGeometry(0.24, 0.30, 0.055),
      materials.ochre,
      [0, -0.14, -0.03],
      [0.22, 0.12, 0.06]
    )
  );

  const scarfSeg2 = new THREE.Group();
  scarfSeg2.position.set(0.02, -0.27, -0.08);
  scarfSeg1.add(scarfSeg2);
  scarfSeg2.add(
    makeMesh(
      new THREE.BoxGeometry(0.21, 0.28, 0.048),
      materials.ochreDeep,
      [0, -0.13, -0.03],
      [0.28, 0.1, 0.05]
    )
  );

  const scarfSeg3 = new THREE.Group();
  scarfSeg3.position.set(0.02, -0.25, -0.09);
  scarfSeg2.add(scarfSeg3);
  scarfSeg3.add(
    makeMesh(
      new THREE.BoxGeometry(0.18, 0.22, 0.04),
      materials.ochre,
      [0, -0.10, -0.02],
      [0.32, 0.08, 0.04]
    )
  );
  // Gold fringe trim at tip of scarf tail
  scarfSeg3.add(
    makeMesh(
      new THREE.BoxGeometry(0.185, 0.045, 0.044),
      materials.brass,
      [0, -0.21, -0.055],
      [0.32, 0.08, 0.04]
    )
  );

  // =========================================================================
  // 7. MAGICKA 2-STYLE VFX: SUNSTONE-GOLD GROUND RING + 6 MIRAGE MOTES
  // =========================================================================
  const vfxGroup = new THREE.Group();
  group.add(vfxGroup);

  // Glowing sunstone-gold ground ring at y = 0.04
  const groundRingGroup = new THREE.Group();
  groundRingGroup.position.set(0, 0.04, 0);
  vfxGroup.add(groundRingGroup);

  const outerRing = makeMesh(
    new THREE.TorusGeometry(0.68, 0.032, 6, 24),
    materials.vfxRing,
    [0, 0, 0],
    [Math.PI / 2, 0, 0],
    [1, 1, 0.45]
  );
  groundRingGroup.add(outerRing);

  const innerRing = makeMesh(
    new THREE.TorusGeometry(0.51, 0.016, 5, 18),
    materials.vfxRingInner,
    [0, 0, 0],
    [Math.PI / 2, 0, 0],
    [1, 1, 0.4]
  );
  groundRingGroup.add(innerRing);

  // 6 geometric sunstone diamond glyphs around the ring
  const ringGlyphs = new THREE.Group();
  groundRingGroup.add(ringGlyphs);
  for (let i = 0; i < 6; i++) {
    const a = (i / 6) * Math.PI * 2;
    const glyph = makeMesh(
      new THREE.OctahedronGeometry(0.052, 0),
      materials.vfxRingInner,
      [Math.cos(a) * 0.68, 0.005, Math.sin(a) * 0.68],
      [0, -a, 0],
      [1.2, 0.28, 0.75]
    );
    ringGlyphs.add(glyph);
  }

  // 6 swirling golden sand-dust / mirage motes spiraling around Zara
  const mirageMotes = [];
  const moteGeo = new THREE.OctahedronGeometry(0.052, 0);
  for (let i = 0; i < 6; i++) {
    const moteScale = 0.75 + (i % 3) * 0.24;
    const moteMesh = makeMesh(moteGeo, materials.vfxMote);
    moteMesh.scale.set(moteScale, moteScale * 1.25, moteScale);
    vfxGroup.add(moteMesh);
    mirageMotes.push({
      mesh: moteMesh,
      phase: (i / 6) * Math.PI * 2,
      speed: 1.05 + (i % 3) * 0.18,
      baseRadius: 0.62 + (i % 2) * 0.18,
      heightOffset: i / 6,
      baseScale: moteScale,
    });
  }

  // Final safeguard: ensure every mesh has flatShading + shadows enabled
  group.traverse((obj) => {
    if (obj.isMesh) {
      obj.castShadow = true;
      obj.receiveShadow = true;
      if (obj.material && 'flatShading' in obj.material) {
        obj.material.flatShading = true;
      }
    }
  });

  // =========================================================================
  // Expose Articulated Limb Pivots for fluid-animator.js
  // =========================================================================
  torsoGroup.name = 'torso';
  headGroup.name = 'head';
  leftArm.name = 'leftArm';
  rightArm.name = 'rightArm';

  group.userData.limbs = {
    torso: torsoGroup,
    head: headGroup,
    leftArm,
    rightArm,
    leftLeg,
    rightLeg,
  };

  // =========================================================================
  // 8. IDLE ANIMATION LOOP: update(t)
  // =========================================================================
  function update(t) {
    const time = typeof t === 'number' && Number.isFinite(t) ? t : 0;

    // 1. Layered organic breathing & fluid desert-scout weight shift
    const breathPrimary = Math.sin(time * 2.05);
    const breathDeep = Math.sin(time * 0.96 + 0.4);
    const breath = breathPrimary * 0.74 + breathDeep * 0.26;
    const weightShift = Math.sin(time * 0.95) * 0.78 + Math.sin(time * 1.9 + 0.5) * 0.22;

    upperBody.position.y = 0.82 + breath * 0.019 - Math.abs(weightShift) * 0.004;
    upperBody.position.x = weightShift * 0.016;
    upperBody.rotation.z = -weightShift * 0.018;

    torsoGroup.scale.set(1 + breath * 0.012, 1 + breath * 0.014, 1 + breath * 0.016);
    torsoGroup.rotation.x = 0.01 + Math.sin(time * 2.05 - 0.45) * 0.018;
    torsoGroup.rotation.y = weightShift * 0.042;
    torsoGroup.rotation.z = weightShift * 0.014;

    // Subtle grounded leg counter-balance during idle weight shift
    leftLeg.rotation.x = weightShift * 0.016;
    leftLeg.rotation.z = -weightShift * 0.012;
    rightLeg.rotation.x = -weightShift * 0.016;
    rightLeg.rotation.z = -weightShift * 0.012;

    // 2. Smooth multi-harmonic head lookout scan & subtle poise tilt
    headGroup.rotation.y = Math.sin(time * 0.78) * 0.095 + Math.sin(time * 1.62 + 0.7) * 0.028;
    headGroup.rotation.x = Math.sin(time * 1.65 + 0.6) * 0.024 + breath * 0.014;
    headGroup.rotation.z = Math.sin(time * 0.64 + 1.2) * 0.024 - weightShift * 0.016;

    // 3. Fluid oasis-scout arm sway with breathing lift & counterbalance
    const armWave = Math.sin(time * 1.75);
    leftArm.rotation.x = 0.08 + armWave * 0.062 + breath * 0.015;
    leftArm.rotation.z = 0.14 + Math.cos(time * 1.35) * 0.026 + breath * 0.014 - weightShift * 0.015;
    rightArm.rotation.x = 0.08 - armWave * 0.062 + breath * 0.015;
    rightArm.rotation.z = -0.14 - Math.cos(time * 1.35) * 0.026 - breath * 0.014 - weightShift * 0.015;

    // 4. Secondary cloth & gear flutter (3-segment keffiyeh scarf, linen tabards, side drapes, canteens)
    const gust = 0.7 + 0.3 * Math.sin(time * 0.85 + 0.4);
    const wind1 = Math.sin(time * 3.1) * gust + Math.sin(time * 5.6 + 0.3) * 0.22;
    const wind2 = Math.sin(time * 3.1 - 0.85) * gust + Math.sin(time * 5.6 - 0.7) * 0.28;
    const wind3 = Math.sin(time * 3.1 - 1.7) * gust + Math.sin(time * 5.6 - 1.5) * 0.34;
    scarfSeg1.rotation.x = 0.12 + wind1 * 0.11;
    scarfSeg1.rotation.y = Math.cos(time * 2.1) * 0.06;
    scarfSeg1.rotation.z = wind1 * 0.085;
    scarfSeg2.rotation.x = 0.14 + wind2 * 0.15;
    scarfSeg2.rotation.y = Math.cos(time * 2.1 - 0.7) * 0.09;
    scarfSeg2.rotation.z = wind2 * 0.115;
    scarfSeg3.rotation.x = 0.16 + wind3 * 0.19;
    scarfSeg3.rotation.y = Math.cos(time * 2.1 - 1.4) * 0.12;
    scarfSeg3.rotation.z = wind3 * 0.145;

    // Linen front & back tabards billowing smoothly in desert breeze
    frontTabardPivot.rotation.x = -0.02 + Math.sin(time * 2.7 - 0.4) * 0.055 * gust;
    frontTabardPivot.rotation.z = Math.sin(time * 2.1) * 0.03 + weightShift * 0.02;
    backTabardPivot.rotation.x = 0.04 + Math.sin(time * 2.7 - 1.1) * 0.075 * gust;
    backTabardPivot.rotation.z = Math.cos(time * 2.1 - 0.6) * 0.035 + weightShift * 0.02;

    // Keffiyeh side folds subtle flutter
    for (let i = 0; i < sideDrapePivots.length; i++) {
      const sd = sideDrapePivots[i];
      sd.pivot.rotation.z = sd.side * (0.015 + Math.sin(time * 3.3 + sd.side * 0.8) * 0.035 * gust);
      sd.pivot.rotation.x = Math.cos(time * 2.6 + sd.side * 0.5) * 0.025 * gust;
    }

    // Twin hip canteens subtle pendulum response
    leftCanteen.rotation.z = -0.16 - weightShift * 0.045 + Math.sin(time * 2.2) * 0.018;
    rightCanteen.rotation.z = 0.16 - weightShift * 0.045 - Math.sin(time * 2.2) * 0.018;

    // 5. Smooth layered sunstone-gold rune aura pulse
    const auraPulse = 0.5 + 0.5 * (Math.sin(time * 2.5) * 0.72 + Math.sin(time * 5.0 + 0.5) * 0.28);
    const ringPulse = 1 + (auraPulse - 0.5) * 0.068;
    const innerPulse = 1 - (auraPulse - 0.5) * 0.055;
    outerRing.scale.set(ringPulse, ringPulse, 0.45);
    innerRing.scale.set(innerPulse, innerPulse, 0.4);
    ringGlyphs.rotation.y = time * 0.48;
    groundRingGroup.rotation.y = -time * 0.14;
    materials.vfxRing.emissiveIntensity = 1.15 + auraPulse * 0.55;
    materials.vfxRingInner.emissiveIntensity = 0.95 + (1 - auraPulse) * 0.48;
    materials.vfxMote.emissiveIntensity = 1.15 + auraPulse * 0.45;
    materials.eyeGlow.emissiveIntensity = 0.58 + auraPulse * 0.24;

    // 6. 6 swirling golden sand-dust / mirage motes spiraling around Zara
    for (let i = 0; i < mirageMotes.length; i++) {
      const m = mirageMotes[i];
      const angle = time * m.speed + m.phase;
      // Ascending & cycling helical height between y = 0.16 and y = 2.02
      const cycle = ((time * 0.28 + m.heightOffset) % 1 + 1) % 1;
      const y = 0.16 + cycle * 1.86;
      // Taper radius slightly near top and bottom for a sand-vortex silhouette
      const radiusEnvelope = Math.sin(cycle * Math.PI) * 0.22 + 0.85;
      const r = m.baseRadius * radiusEnvelope + Math.sin(time * 2.4 + m.phase) * 0.05;

      m.mesh.position.set(Math.cos(angle) * r, y, Math.sin(angle) * r);
      m.mesh.rotation.x = time * 2.2 + m.phase;
      m.mesh.rotation.y = time * 2.8 - m.phase;

      // Smooth fade-in/out scale at bottom and top of spiral
      const pop = Math.sin(cycle * Math.PI);
      const s = Math.max(0.001, m.baseScale * (0.45 + pop * 0.75));
      m.mesh.scale.set(s, s * 1.25, s);
    }
  }

  // Initialize at t = 0 so motes start on their spiral paths cleanly
  update(0);

  return { group, update };
}
