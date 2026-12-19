/**
 * Jax "Geiger" Mercer — Radioactive Wasteland Bunker Salvager
 * Stylized low-poly 3D Three.js character model inspired by RuneScape & Magicka 2
 * chunky isometric proportions.
 *
 * Contract:
 *   export function createCharacter(THREE) -> { group, update(t) }
 *   - Feet resting cleanly at y = 0
 *   - Total height ~2.2 units
 *   - Facing +Z
 *   - Zero external imports
 */

export function createCharacter(THREE) {
  const group = new THREE.Group();
  group.name = 'fallout_drifter_jax_mercer';

  // --- Shared Material Factory (flatShading: true on all MeshStandardMaterials) ---
  function makeMat(color, opts = {}) {
    return new THREE.MeshStandardMaterial({
      color,
      flatShading: true,
      roughness: opts.roughness !== undefined ? opts.roughness : 0.78,
      metalness: opts.metalness !== undefined ? opts.metalness : 0.12,
      emissive: opts.emissive !== undefined ? opts.emissive : 0x000000,
      emissiveIntensity: opts.emissiveIntensity !== undefined ? opts.emissiveIntensity : 0,
      transparent: Boolean(opts.transparent),
      opacity: opts.opacity !== undefined ? opts.opacity : 1,
      side: opts.side !== undefined ? opts.side : THREE.FrontSide,
    });
  }

  // Helper to create a mesh with shadows enabled per contract
  function addMesh(parent, geometry, material, pos = [0, 0, 0], rot = [0, 0, 0], scale = [1, 1, 1]) {
    const mesh = new THREE.Mesh(geometry, material);
    mesh.position.set(pos[0], pos[1], pos[2]);
    mesh.rotation.set(rot[0], rot[1], rot[2]);
    mesh.scale.set(scale[0], scale[1], scale[2]);
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    parent.add(mesh);
    return mesh;
  }

  // --- Color Palette ---
  const matCharcoal = makeMat(0x27272a, { roughness: 0.85, metalness: 0.08 });
  const matCharcoalDark = makeMat(0x18181b, { roughness: 0.88, metalness: 0.12 });
  const matHazmatYellow = makeMat(0xeab308, { roughness: 0.65, metalness: 0.1 });
  const matHazmatOchre = makeMat(0xca8a04, { roughness: 0.72, metalness: 0.12 });
  const matScrapSteel = makeMat(0x52525b, { roughness: 0.48, metalness: 0.68 });
  const matScrapLight = makeMat(0x71717a, { roughness: 0.42, metalness: 0.75 });
  const matRust = makeMat(0x7c2d12, { roughness: 0.82, metalness: 0.35 });
  const matLeather = makeMat(0x3f2e21, { roughness: 0.82, metalness: 0.08 });
  const matSkin = makeMat(0xd6a582, { roughness: 0.75, metalness: 0.02 });
  const matBrass = makeMat(0xb45309, { roughness: 0.4, metalness: 0.72 });

  // Emissive Materials (animated in update(t))
  const matGoggleGlow = makeMat(0xc084fc, {
    roughness: 0.2,
    metalness: 0.15,
    emissive: 0xc084fc,
    emissiveIntensity: 1.65,
  });
  const matGeigerDial = makeMat(0x4ade80, {
    roughness: 0.25,
    metalness: 0.1,
    emissive: 0x22c55e,
    emissiveIntensity: 1.35,
  });
  const matRadCore = makeMat(0xa3e635, {
    roughness: 0.25,
    metalness: 0.15,
    emissive: 0x84cc16,
    emissiveIntensity: 1.4,
  });
  const matRingOuter = makeMat(0xc084fc, {
    roughness: 0.25,
    metalness: 0.1,
    emissive: 0xc084fc,
    emissiveIntensity: 1.5,
    transparent: true,
    opacity: 0.78,
  });
  const matRingInner = makeMat(0xd8b4fe, {
    roughness: 0.25,
    metalness: 0.1,
    emissive: 0xc084fc,
    emissiveIntensity: 1.15,
    transparent: true,
    opacity: 0.55,
  });
  const matMoteViolet = makeMat(0xc084fc, {
    roughness: 0.2,
    metalness: 0.1,
    emissive: 0xc084fc,
    emissiveIntensity: 1.8,
    transparent: true,
    opacity: 0.88,
  });
  const matMoteLime = makeMat(0xa3e635, {
    roughness: 0.2,
    metalness: 0.1,
    emissive: 0x84cc16,
    emissiveIntensity: 1.7,
    transparent: true,
    opacity: 0.88,
  });

  // =========================================================================
  // 1. LEGS & HEAVY ARMORED BOOTS (Feet rest cleanly at y = 0.00)
  // =========================================================================
  const legsGroup = new THREE.Group();
  group.add(legsGroup);

  const hipY = 0.80;

  function buildLeg(side) {
    // side: +1 = Left (+X), -1 = Right (-X) since character faces +Z
    const leg = new THREE.Group();
    leg.name = side === 1 ? 'leftLeg' : 'rightLeg';
    const xPos = side * 0.21;
    leg.position.set(xPos, hipY, 0);

    // Offset child keeps hip pivot at y = hipY while boots rest cleanly at y = 0.00
    const legMeshGroup = new THREE.Group();
    legMeshGroup.position.set(0, -hipY, 0);
    leg.add(legMeshGroup);

    // Heavy armored boot sole — height 0.08, center at y = 0.04 => bottom at y = 0.00
    addMesh(legMeshGroup, new THREE.BoxGeometry(0.24, 0.08, 0.38), matCharcoalDark, [0, 0.04, 0.04]);
    // Heel lug
    addMesh(legMeshGroup, new THREE.BoxGeometry(0.22, 0.04, 0.12), matScrapSteel, [0, 0.02, -0.10]);
    // Boot vamp / upper foot
    addMesh(legMeshGroup, new THREE.BoxGeometry(0.22, 0.14, 0.30), matLeather, [0, 0.14, 0.03]);
    // Armored steel toe cap
    addMesh(legMeshGroup, new THREE.BoxGeometry(0.24, 0.12, 0.14), matScrapSteel, [0, 0.13, 0.16], [0.16, 0, 0]);
    // Ankle / shin greave
    addMesh(legMeshGroup, new THREE.CylinderGeometry(0.115, 0.13, 0.32, 7), matCharcoalDark, [0, 0.34, 0.0]);
    // Front shin armor plate
    addMesh(legMeshGroup, new THREE.BoxGeometry(0.15, 0.24, 0.08), matScrapSteel, [0, 0.34, 0.10], [-0.08, 0, 0]);
    // Hazmat yellow boot strap
    addMesh(legMeshGroup, new THREE.BoxGeometry(0.23, 0.055, 0.24), matHazmatYellow, [0, 0.24, 0.01]);
    // Chunky knee pad
    addMesh(legMeshGroup, new THREE.BoxGeometry(0.17, 0.13, 0.11), matScrapLight, [0, 0.51, 0.10], [0.12, 0, 0]);
    // Upper thigh (tucked under trench coat skirt)
    addMesh(legMeshGroup, new THREE.CylinderGeometry(0.125, 0.11, 0.32, 7), matCharcoal, [0, 0.66, 0.0]);

    legsGroup.add(leg);
    return leg;
  }

  const leftLeg = buildLeg(1);   // Left leg (+X)
  const rightLeg = buildLeg(-1); // Right leg (-X)

  // =========================================================================
  // 2. UPPER BODY ROOT (Moves gently with idle breathing)
  // =========================================================================
  const bodyRoot = new THREE.Group();
  bodyRoot.position.set(0, 0.80, 0);
  group.add(bodyRoot);

  // Pelvis / hip core
  addMesh(bodyRoot, new THREE.CylinderGeometry(0.26, 0.29, 0.18, 8), matCharcoal, [0, 0.04, 0]);

  // --- Flared Charcoal & Hazmat-Yellow Trench Coat Skirt (independently articulated panels) ---
  const coatSkirtGroup = new THREE.Group();
  bodyRoot.add(coatSkirtGroup);

  function makeCoatFlapPivot(px, py, pz) {
    const pivot = new THREE.Group();
    pivot.position.set(px, py, pz);
    coatSkirtGroup.add(pivot);
    const content = new THREE.Group();
    content.position.set(-px, -py, -pz);
    pivot.add(content);
    return { pivot, content };
  }

  // Back coat tail (flares outward toward -Z)
  const coatBack = makeCoatFlapPivot(0, 0.02, -0.15);
  addMesh(coatBack.content, new THREE.BoxGeometry(0.56, 0.52, 0.10), matCharcoal, [0, -0.22, -0.20], [0.22, 0, 0]);
  // Yellow hazard hem trim on back tail
  addMesh(coatBack.content, new THREE.BoxGeometry(0.58, 0.075, 0.11), matHazmatYellow, [0, -0.45, -0.25], [0.22, 0, 0]);

  // Left flared coat flap (+X)
  const coatLeft = makeCoatFlapPivot(0.24, 0.02, -0.02);
  addMesh(coatLeft.content, new THREE.BoxGeometry(0.12, 0.50, 0.42), matCharcoal, [0.30, -0.21, -0.02], [0, 0.08, 0.20]);
  addMesh(coatLeft.content, new THREE.BoxGeometry(0.13, 0.07, 0.44), matHazmatYellow, [0.35, -0.44, -0.02], [0, 0.08, 0.20]);

  // Right flared coat flap (-X)
  const coatRight = makeCoatFlapPivot(-0.24, 0.02, -0.02);
  addMesh(coatRight.content, new THREE.BoxGeometry(0.12, 0.50, 0.42), matCharcoal, [-0.30, -0.21, -0.02], [0, -0.08, -0.20]);
  addMesh(coatRight.content, new THREE.BoxGeometry(0.13, 0.07, 0.44), matHazmatYellow, [-0.35, -0.44, -0.02], [0, -0.08, -0.20]);

  // Front split coat lapels (left and right of +Z opening)
  const coatFrontLeft = makeCoatFlapPivot(0.16, 0.02, 0.16);
  addMesh(coatFrontLeft.content, new THREE.BoxGeometry(0.18, 0.46, 0.09), matCharcoal, [0.19, -0.20, 0.19], [-0.16, -0.22, 0.12]);
  addMesh(coatFrontLeft.content, new THREE.BoxGeometry(0.19, 0.065, 0.10), matHazmatYellow, [0.22, -0.41, 0.23], [-0.16, -0.22, 0.12]);

  const coatFrontRight = makeCoatFlapPivot(-0.16, 0.02, 0.16);
  addMesh(coatFrontRight.content, new THREE.BoxGeometry(0.18, 0.46, 0.09), matCharcoal, [-0.19, -0.20, 0.19], [-0.16, 0.22, -0.12]);
  addMesh(coatFrontRight.content, new THREE.BoxGeometry(0.19, 0.065, 0.10), matHazmatYellow, [-0.22, -0.41, 0.23], [-0.16, 0.22, -0.12]);

  // --- Utility Belt, Buckle, Pouches & Hip-Mounted Geiger Counter ---
  const beltGroup = new THREE.Group();
  beltGroup.position.set(0, 0.08, 0);
  bodyRoot.add(beltGroup);

  addMesh(beltGroup, new THREE.BoxGeometry(0.60, 0.11, 0.44), matLeather, [0, 0, 0]);
  // Heavy brass/steel belt buckle (+Z)
  addMesh(beltGroup, new THREE.BoxGeometry(0.16, 0.13, 0.08), matBrass, [0, 0, 0.22]);
  addMesh(beltGroup, new THREE.BoxGeometry(0.08, 0.07, 0.09), matCharcoalDark, [0, 0, 0.23]);

  // Right hip salvage pouch (-X)
  addMesh(beltGroup, new THREE.BoxGeometry(0.12, 0.16, 0.18), matLeather, [-0.33, -0.02, 0.06]);
  addMesh(beltGroup, new THREE.BoxGeometry(0.13, 0.05, 0.19), matHazmatOchre, [-0.33, 0.04, 0.06]);

  // Back canteen / utility canister (-Z)
  addMesh(beltGroup, new THREE.CylinderGeometry(0.07, 0.07, 0.18, 7), matScrapSteel, [-0.14, -0.01, -0.24]);
  addMesh(beltGroup, new THREE.BoxGeometry(0.16, 0.14, 0.10), matLeather, [0.12, -0.01, -0.24]);

  // --- Hip-Mounted Geiger Counter with Glowing Green Dial (Left Hip +X) ---
  const geigerGroup = new THREE.Group();
  geigerGroup.position.set(0.35, -0.04, 0.10);
  geigerGroup.rotation.set(0.06, 0.35, -0.14);
  beltGroup.add(geigerGroup);

  // Main hazmat-yellow rugged casing
  addMesh(geigerGroup, new THREE.BoxGeometry(0.14, 0.20, 0.16), matHazmatYellow, [0, 0, 0]);
  // Armored dark metal bezel/bumper
  addMesh(geigerGroup, new THREE.BoxGeometry(0.15, 0.04, 0.17), matCharcoalDark, [0, 0.09, 0]);
  addMesh(geigerGroup, new THREE.BoxGeometry(0.15, 0.04, 0.17), matCharcoalDark, [0, -0.09, 0]);
  // Glowing green analog dial face (angled outward +X/+Z)
  addMesh(geigerGroup, new THREE.CylinderGeometry(0.052, 0.052, 0.03, 8), matCharcoalDark, [0.07, 0.02, 0.01], [0, 0, Math.PI / 2]);
  const geigerDialMesh = addMesh(
    geigerGroup,
    new THREE.CylinderGeometry(0.042, 0.042, 0.035, 8),
    matGeigerDial,
    [0.073, 0.02, 0.01],
    [0, 0, Math.PI / 2]
  );
  // Tiny needle across dial (animated with Geiger radiation ticks)
  const geigerNeedleMesh = addMesh(geigerGroup, new THREE.BoxGeometry(0.01, 0.038, 0.01), matCharcoalDark, [0.092, 0.025, 0.015], [0.4, 0, 0]);
  // Clipped cylindrical Geiger wand/probe on front side
  addMesh(geigerGroup, new THREE.CylinderGeometry(0.024, 0.028, 0.22, 6), matScrapLight, [0.03, 0.02, 0.10], [0.2, 0, 0]);
  addMesh(geigerGroup, new THREE.CylinderGeometry(0.018, 0.018, 0.04, 6), matGeigerDial, [0.03, 0.13, 0.12], [0.2, 0, 0]);

  // =========================================================================
  // 3. CHUNKY HEROIC TORSO, COAT LAPELS, COLLAR & BACKPACK
  // =========================================================================
  const torsoGroup = new THREE.Group();
  torsoGroup.position.set(0, 0.14, 0);
  bodyRoot.add(torsoGroup);

  // Broad heroic tapered torso core (height 0.56, y = 0.0 to 0.56 => world y ~ 0.94 to 1.50)
  addMesh(torsoGroup, new THREE.CylinderGeometry(0.36, 0.27, 0.56, 8), matCharcoal, [0, 0.28, 0]);
  // Hazmat-yellow inner vest / chest plate (+Z)
  addMesh(torsoGroup, new THREE.BoxGeometry(0.34, 0.46, 0.14), matHazmatYellow, [0, 0.27, 0.18]);
  // Weathered dark chest armor panel over sternum
  addMesh(torsoGroup, new THREE.BoxGeometry(0.24, 0.22, 0.07), matScrapSteel, [0, 0.34, 0.24]);
  // Radiation warning badge (tiny yellow triangle-like diamond)
  addMesh(torsoGroup, new THREE.OctahedronGeometry(0.045, 0), matHazmatYellow, [0, 0.35, 0.28], [0, 0, Math.PI / 4], [1, 1, 0.3]);

  // Heavy flared coat lapels framing the yellow vest
  addMesh(torsoGroup, new THREE.BoxGeometry(0.14, 0.48, 0.14), matCharcoal, [0.21, 0.28, 0.18], [0, -0.25, -0.14]);
  addMesh(torsoGroup, new THREE.BoxGeometry(0.14, 0.48, 0.14), matCharcoal, [-0.21, 0.28, 0.18], [0, 0.25, 0.14]);
  // Yellow trim stripe along lapel edges
  addMesh(torsoGroup, new THREE.BoxGeometry(0.035, 0.44, 0.15), matHazmatYellow, [0.15, 0.28, 0.20], [0, -0.25, -0.14]);
  addMesh(torsoGroup, new THREE.BoxGeometry(0.035, 0.44, 0.15), matHazmatYellow, [-0.15, 0.28, 0.20], [0, 0.25, 0.14]);

  // Diagonal leather bandolier strap across chest
  addMesh(torsoGroup, new THREE.BoxGeometry(0.09, 0.64, 0.44), matLeather, [0, 0.30, 0.02], [0, 0, 0.62]);

  // High upturned trench coat collar framing neck & jaw
  addMesh(torsoGroup, new THREE.BoxGeometry(0.46, 0.20, 0.10), matCharcoal, [0, 0.56, -0.16], [-0.28, 0, 0]);
  addMesh(torsoGroup, new THREE.BoxGeometry(0.10, 0.18, 0.30), matCharcoal, [0.23, 0.55, -0.02], [0, 0.18, -0.24]);
  addMesh(torsoGroup, new THREE.BoxGeometry(0.10, 0.18, 0.30), matCharcoal, [-0.23, 0.55, -0.02], [0, -0.18, 0.24]);
  // Yellow inner collar lining
  addMesh(torsoGroup, new THREE.BoxGeometry(0.40, 0.14, 0.06), matHazmatYellow, [0, 0.56, -0.12], [-0.28, 0, 0]);

  // Compact Bunker Salvager Backpack on Back (-Z)
  const packGroup = new THREE.Group();
  packGroup.position.set(0, 0.30, -0.28);
  torsoGroup.add(packGroup);

  addMesh(packGroup, new THREE.BoxGeometry(0.40, 0.42, 0.22), matCharcoalDark, [0, 0, 0]);
  addMesh(packGroup, new THREE.BoxGeometry(0.42, 0.10, 0.24), matHazmatYellow, [0, 0.12, 0]);
  // Salvaged glowing containment canister strapped to side of pack
  addMesh(packGroup, new THREE.CylinderGeometry(0.065, 0.065, 0.28, 7), matScrapSteel, [-0.14, 0.02, -0.12]);
  addMesh(packGroup, new THREE.CylinderGeometry(0.052, 0.052, 0.14, 7), matRadCore, [-0.14, 0.02, -0.12]);
  // Scrap radio antenna stub (pivoted at base for wasteland wind vibration)
  const antennaPivot = new THREE.Group();
  antennaPivot.position.set(0.16, 0.14, -0.04);
  packGroup.add(antennaPivot);
  addMesh(antennaPivot, new THREE.CylinderGeometry(0.012, 0.018, 0.30, 5), matScrapLight, [0, 0.14, 0], [-0.15, 0, -0.1]);

  // =========================================================================
  // 4. ASYMMETRIC SCRAP SHOULDER PAULDRON (Left +X) & ARMS + RAD-BATON (Right -X)
  // =========================================================================

  // --- LEFT ARM (+X) with Heavy Asymmetric Scrap Shoulder Pauldron ---
  const leftArmPivot = new THREE.Group();
  leftArmPivot.position.set(0.40, 0.46, 0.0);
  torsoGroup.add(leftArmPivot);

  // Heavy asymmetric scrap pauldron mounted on left shoulder
  const pauldronGroup = new THREE.Group();
  pauldronGroup.position.set(0.06, 0.08, 0);
  pauldronGroup.rotation.set(0, 0, -0.28);
  leftArmPivot.add(pauldronGroup);

  // Main curved scrap armor plate (chunky layered boxes/cylinder arc)
  addMesh(pauldronGroup, new THREE.CylinderGeometry(0.20, 0.24, 0.26, 7, 1, false, -0.3, Math.PI + 0.6), matScrapSteel, [0, 0, 0], [0, 0, Math.PI / 2]);
  addMesh(pauldronGroup, new THREE.BoxGeometry(0.26, 0.10, 0.34), matScrapLight, [0.02, 0.10, 0], [0, 0, -0.18]);
  // Rusted welded overlay scrap plate
  addMesh(pauldronGroup, new THREE.BoxGeometry(0.18, 0.07, 0.24), matRust, [0.09, 0.14, 0.04], [0.1, 0.12, -0.26]);
  // Hazmat-yellow caution stripe across pauldron
  addMesh(pauldronGroup, new THREE.BoxGeometry(0.27, 0.05, 0.09), matHazmatYellow, [0.02, 0.12, 0.08], [0, 0, -0.18]);
  // Chunky scrap bolts / rivets
  addMesh(pauldronGroup, new THREE.CylinderGeometry(0.024, 0.024, 0.04, 6), matBrass, [0.12, 0.16, -0.09], [0, 0, -0.3]);
  addMesh(pauldronGroup, new THREE.CylinderGeometry(0.024, 0.024, 0.04, 6), matBrass, [0.12, 0.16, 0.11], [0, 0, -0.3]);

  // Left upper arm & coat sleeve
  addMesh(leftArmPivot, new THREE.CylinderGeometry(0.11, 0.10, 0.30, 7), matCharcoal, [0.06, -0.14, 0.02], [0.08, 0, 0.14]);
  // Yellow sleeve cuff band
  addMesh(leftArmPivot, new THREE.CylinderGeometry(0.115, 0.115, 0.06, 7), matHazmatYellow, [0.09, -0.28, 0.05], [0.18, 0, 0.10]);
  // Left forearm & armored gauntlet
  addMesh(leftArmPivot, new THREE.CylinderGeometry(0.095, 0.085, 0.24, 7), matLeather, [0.10, -0.40, 0.10], [0.35, 0, 0.08]);
  // Left clenched chunky glove
  addMesh(leftArmPivot, new THREE.BoxGeometry(0.14, 0.13, 0.15), matCharcoalDark, [0.11, -0.53, 0.16], [0.25, 0, 0]);

  // --- RIGHT ARM (-X) Holding Salvaged Rad-Baton / Crowbar ---
  const rightArmPivot = new THREE.Group();
  rightArmPivot.position.set(-0.40, 0.46, 0.0);
  torsoGroup.add(rightArmPivot);

  // Asymmetric smaller stitched coat shoulder pad on right side
  addMesh(rightArmPivot, new THREE.BoxGeometry(0.18, 0.10, 0.24), matCharcoalDark, [-0.04, 0.05, 0], [0, 0, 0.22]);
  addMesh(rightArmPivot, new THREE.BoxGeometry(0.19, 0.04, 0.08), matHazmatYellow, [-0.04, 0.08, 0], [0, 0, 0.22]);

  // Right upper arm
  addMesh(rightArmPivot, new THREE.CylinderGeometry(0.11, 0.10, 0.30, 7), matCharcoal, [-0.06, -0.14, 0.03], [-0.15, 0, -0.12]);
  // Yellow sleeve cuff band
  addMesh(rightArmPivot, new THREE.CylinderGeometry(0.115, 0.115, 0.06, 7), matHazmatYellow, [-0.08, -0.27, 0.08], [-0.35, 0, -0.08]);

  // Right forearm + hand + weapon sub-group for wrist/baton sway
  const rightHandGroup = new THREE.Group();
  rightHandGroup.position.set(-0.09, -0.32, 0.10);
  rightArmPivot.add(rightHandGroup);

  addMesh(rightHandGroup, new THREE.CylinderGeometry(0.095, 0.085, 0.24, 7), matLeather, [0, -0.09, 0.08], [-0.65, 0, -0.05]);
  // Chunky armored glove gripping weapon
  addMesh(rightHandGroup, new THREE.BoxGeometry(0.15, 0.13, 0.15), matCharcoalDark, [-0.01, -0.17, 0.18], [-0.4, 0, 0]);

  // --- Salvaged Rad-Baton / Crowbar ---
  const batonGroup = new THREE.Group();
  batonGroup.position.set(-0.02, -0.17, 0.21);
  // Angled forward (+Z) and slightly upward/outward for strong isometric silhouette
  batonGroup.rotation.set(0.92, -0.14, 0.18);
  rightHandGroup.add(batonGroup);

  // Wrapped grip handle
  addMesh(batonGroup, new THREE.CylinderGeometry(0.036, 0.036, 0.26, 6), matLeather, [0, -0.08, 0]);
  // Pommel end-cap
  addMesh(batonGroup, new THREE.CylinderGeometry(0.048, 0.042, 0.06, 6), matScrapSteel, [0, -0.22, 0]);
  // Main forged hexagonal crowbar shaft
  addMesh(batonGroup, new THREE.CylinderGeometry(0.032, 0.034, 0.68, 6), matScrapSteel, [0, 0.34, 0]);
  // Hazmat-yellow warning tape wrap near mid-shaft
  addMesh(batonGroup, new THREE.CylinderGeometry(0.039, 0.039, 0.11, 6), matHazmatYellow, [0, 0.18, 0]);
  // Salvaged radioactive capacitor collar & glowing emitter core
  addMesh(batonGroup, new THREE.CylinderGeometry(0.058, 0.058, 0.05, 6), matCharcoalDark, [0, 0.42, 0]);
  addMesh(batonGroup, new THREE.CylinderGeometry(0.050, 0.050, 0.15, 6), matRadCore, [0, 0.50, 0]);
  addMesh(batonGroup, new THREE.CylinderGeometry(0.058, 0.058, 0.05, 6), matCharcoalDark, [0, 0.58, 0]);
  // Hooked crowbar prying claw at top
  addMesh(batonGroup, new THREE.BoxGeometry(0.06, 0.14, 0.05), matScrapLight, [0, 0.70, 0.03], [0.42, 0, 0]);
  addMesh(batonGroup, new THREE.BoxGeometry(0.07, 0.13, 0.04), matRust, [0, 0.76, 0.11], [1.18, 0, 0]);
  // Twin forked pry tips
  addMesh(batonGroup, new THREE.BoxGeometry(0.022, 0.09, 0.03), matScrapLight, [-0.022, 0.74, 0.18], [1.75, 0, 0]);
  addMesh(batonGroup, new THREE.BoxGeometry(0.022, 0.09, 0.03), matScrapLight, [0.022, 0.74, 0.18], [1.75, 0, 0]);

  // =========================================================================
  // 5. SCULPTED HEAD, HALF-FACE RESPIRATOR MASK & GLOWING VIOLET GOGGLES
  //    Head sits around world y = 1.54 to 2.18 (total height ~2.2 units)
  // =========================================================================
  const headGroup = new THREE.Group();
  headGroup.position.set(0, 0.58, 0.02); // world y ~ 1.52
  torsoGroup.add(headGroup);

  // Sturdy neck
  addMesh(headGroup, new THREE.CylinderGeometry(0.11, 0.13, 0.12, 7), matCharcoalDark, [0, 0.04, 0]);

  // Chunky sculpted low-poly head (world y ~ 1.62 to 2.04)
  addMesh(headGroup, new THREE.BoxGeometry(0.36, 0.38, 0.36), matSkin, [0, 0.27, 0]);
  // Sculpted brow ridge & jaw bevel
  addMesh(headGroup, new THREE.BoxGeometry(0.38, 0.10, 0.38), matSkin, [0, 0.36, 0.01]);
  addMesh(headGroup, new THREE.BoxGeometry(0.32, 0.14, 0.34), matSkin, [0, 0.12, 0.01]);

  // Battered Salvager Hood / Armored Beanie-Cap with Visor (reaches world y ~ 2.18)
  addMesh(headGroup, new THREE.BoxGeometry(0.41, 0.20, 0.42), matCharcoal, [0, 0.47, -0.02]);
  // Top crown bevel (top at local y = 0.64 => world y ~ 2.16-2.18)
  addMesh(headGroup, new THREE.CylinderGeometry(0.17, 0.23, 0.14, 7), matCharcoal, [0, 0.59, -0.03]);
  // Hazmat-yellow helmet/cap center stripe
  addMesh(headGroup, new THREE.BoxGeometry(0.10, 0.18, 0.43), matHazmatYellow, [0, 0.51, -0.02]);
  // Short armored cap brim facing +Z
  addMesh(headGroup, new THREE.BoxGeometry(0.36, 0.05, 0.16), matCharcoalDark, [0, 0.43, 0.23], [0.16, 0, 0]);
  // Side ear guards
  addMesh(headGroup, new THREE.BoxGeometry(0.06, 0.16, 0.18), matCharcoalDark, [0.20, 0.31, -0.02]);
  addMesh(headGroup, new THREE.BoxGeometry(0.06, 0.16, 0.18), matCharcoalDark, [-0.20, 0.31, -0.02]);

  // --- Half-Face Respirator Mask (+Z lower face) ---
  const maskGroup = new THREE.Group();
  maskGroup.position.set(0, 0.16, 0.19);
  headGroup.add(maskGroup);

  // Main angular respirator snout
  addMesh(maskGroup, new THREE.BoxGeometry(0.24, 0.17, 0.14), matCharcoalDark, [0, 0, 0.02]);
  // Front metallic vent grille
  addMesh(maskGroup, new THREE.CylinderGeometry(0.065, 0.075, 0.07, 6), matScrapSteel, [0, -0.01, 0.09], [Math.PI / 2, 0, 0]);
  addMesh(maskGroup, new THREE.CylinderGeometry(0.042, 0.042, 0.08, 6), matCharcoal, [0, -0.01, 0.095], [Math.PI / 2, 0, 0]);

  // Left & Right circular side filter canisters with hazmat-yellow bands
  for (const side of [-1, 1]) {
    const canister = new THREE.Group();
    canister.position.set(side * 0.145, -0.02, 0.02);
    canister.rotation.set(0, side * 0.45, Math.PI / 2);
    maskGroup.add(canister);

    addMesh(canister, new THREE.CylinderGeometry(0.058, 0.058, 0.10, 8), matScrapSteel, [0, 0, 0]);
    addMesh(canister, new THREE.CylinderGeometry(0.061, 0.061, 0.032, 8), matHazmatYellow, [0, 0.01, 0]);
    addMesh(canister, new THREE.CylinderGeometry(0.044, 0.044, 0.02, 8), matCharcoalDark, [0, -side * 0.055, 0]);
  }

  // Mask side harness straps wrapping cheeks
  addMesh(headGroup, new THREE.BoxGeometry(0.40, 0.05, 0.36), matLeather, [0, 0.16, 0.01]);

  // --- Glowing Violet (#c084fc) Salvager Goggles (+Z upper face) ---
  const gogglesGroup = new THREE.Group();
  gogglesGroup.position.set(0, 0.31, 0.19);
  headGroup.add(gogglesGroup);

  // Thick goggle head-strap wrapping around head
  addMesh(headGroup, new THREE.BoxGeometry(0.40, 0.075, 0.39), matCharcoalDark, [0, 0.31, 0.0]);
  // Center bridge between lenses
  addMesh(gogglesGroup, new THREE.BoxGeometry(0.08, 0.06, 0.07), matScrapSteel, [0, 0.0, 0.01]);

  // Twin chunky steel-rimmed glowing violet lenses
  for (const side of [-1, 1]) {
    // Outer chunky metal rim
    addMesh(
      gogglesGroup,
      new THREE.CylinderGeometry(0.082, 0.086, 0.08, 8),
      matScrapLight,
      [side * 0.095, 0, 0.02],
      [Math.PI / 2, 0, 0]
    );
    // Glowing violet lens glass
    addMesh(
      gogglesGroup,
      new THREE.CylinderGeometry(0.062, 0.062, 0.086, 8),
      matGoggleGlow,
      [side * 0.095, 0, 0.026],
      [Math.PI / 2, 0, 0]
    );
  }

  // =========================================================================
  // 6. MAGICKA 2-STYLE VFX: GLOWING GROUND RING (y = 0.04) + 6 FALLOUT MOTES
  // =========================================================================
  const vfxGroup = new THREE.Group();
  group.add(vfxGroup);

  // Glowing fallout-violet ground ring at y = 0.04
  const groundRingGroup = new THREE.Group();
  groundRingGroup.position.set(0, 0.04, 0);
  vfxGroup.add(groundRingGroup);

  const outerRingMesh = addMesh(
    groundRingGroup,
    new THREE.TorusGeometry(0.74, 0.026, 6, 24),
    matRingOuter,
    [0, 0, 0],
    [Math.PI / 2, 0, 0]
  );
  const innerRingMesh = addMesh(
    groundRingGroup,
    new THREE.TorusGeometry(0.56, 0.013, 5, 18),
    matRingInner,
    [0, 0, 0],
    [Math.PI / 2, 0, 0]
  );

  // 4 radial rune/hazard ticks on the ground ring so rotation reads cleanly
  for (let i = 0; i < 4; i++) {
    const angle = (i * Math.PI) / 2;
    addMesh(
      groundRingGroup,
      new THREE.BoxGeometry(0.14, 0.016, 0.05),
      matRingOuter,
      [Math.cos(angle) * 0.65, 0, Math.sin(angle) * 0.65],
      [0, -angle, 0]
    );
  }

  // 6 Rising Radioactive Purple & Lime Ember Motes
  const motes = [];
  const moteGeo = new THREE.OctahedronGeometry(0.055, 0);
  for (let i = 0; i < 6; i++) {
    const isLime = i % 2 === 1;
    const mat = isLime ? matMoteLime : matMoteViolet;
    const mesh = addMesh(vfxGroup, moteGeo, mat, [0, 0.2, 0]);
    motes.push({
      mesh,
      phase: i / 6,
      angleOffset: (i * Math.PI * 2) / 6,
      radius: 0.56 + (i % 3) * 0.13,
      speed: 0.26 + (i % 2) * 0.07,
      spinSpeed: 1.6 + i * 0.25,
      baseScale: isLime ? 0.85 : 1.05,
    });
  }

  // =========================================================================
  // Expose Articulated Limb Pivots for fluid-animator.js
  // =========================================================================
  torsoGroup.name = 'torso';
  headGroup.name = 'head';
  leftArmPivot.name = 'leftArm';
  rightArmPivot.name = 'rightArm';

  group.userData.limbs = {
    torso: torsoGroup,
    head: headGroup,
    leftArm: leftArmPivot,
    rightArm: rightArmPivot,
    leftLeg,
    rightLeg,
  };

  // =========================================================================
  // 7. ANIMATION LOOP — update(t)
  // =========================================================================
  function update(t) {
    const time = typeof t === 'number' && Number.isFinite(t) ? t : 0;

    // 1. Layered respirator breathing & heavy-salvager subtle weight shift
    const breathPrimary = Math.sin(time * 2.15);
    const breathDeep = Math.sin(time * 1.02 + 0.45);
    const breath = breathPrimary * 0.72 + breathDeep * 0.28;
    const weightShift = Math.sin(time * 0.86) * 0.76 + Math.sin(time * 1.72 + 0.5) * 0.24;

    bodyRoot.position.y = 0.80 + breath * 0.022 - Math.abs(weightShift) * 0.004;
    bodyRoot.position.x = weightShift * 0.015;
    bodyRoot.rotation.z = -weightShift * 0.016;

    torsoGroup.rotation.x = 0.025 + Math.sin(time * 2.15 - 0.35) * 0.024 + breathDeep * 0.008;
    torsoGroup.rotation.y = weightShift * 0.036;
    torsoGroup.rotation.z = weightShift * 0.014;
    torsoGroup.scale.set(1 + breath * 0.012, 1 + breath * 0.01, 1 + breath * 0.016);

    // Grounded leg counter-balance during idle weight shift
    leftLeg.rotation.x = weightShift * 0.016;
    leftLeg.rotation.z = -weightShift * 0.012;
    rightLeg.rotation.x = -weightShift * 0.016;
    rightLeg.rotation.z = -weightShift * 0.012;

    // 2. Smooth multi-harmonic head lookout scan, alertness & respirator heave
    headGroup.rotation.y = Math.sin(time * 0.78) * 0.13 + Math.sin(time * 1.55 + 0.7) * 0.03;
    headGroup.rotation.x = -0.02 + Math.sin(time * 1.65) * 0.028 + breath * 0.014;
    headGroup.rotation.z = Math.sin(time * 0.58 + 1.0) * 0.025 - weightShift * 0.015;
    maskGroup.position.y = 0.16 + breathPrimary * 0.0035;

    // 3. Fluid arm & salvaged rad-baton sway with phase-delayed wrist follow-through
    const armWave = Math.sin(time * 1.58);
    const armLag = Math.sin(time * 1.58 - 0.65);
    leftArmPivot.rotation.x = armWave * 0.068 + breath * 0.016;
    leftArmPivot.rotation.z = -0.04 + Math.sin(time * 1.08) * 0.032 - weightShift * 0.016;

    rightArmPivot.rotation.x = -0.08 - armWave * 0.062 + breath * 0.014;
    rightArmPivot.rotation.z = 0.05 + Math.cos(time * 1.25) * 0.028 - weightShift * 0.016;
    rightHandGroup.rotation.x = -armLag * 0.065 + Math.sin(time * 2.15 - 0.6) * 0.03;
    rightHandGroup.rotation.z = Math.sin(time * 1.35 - 0.4) * 0.04;

    // 4. Secondary wasteland wind billow on articulated trench coat flaps, antenna & Geiger counter
    const gust = 0.72 + 0.28 * Math.sin(time * 0.9 + 0.5);
    const windBack = Math.sin(time * 2.75) * gust + Math.sin(time * 5.2 + 0.4) * 0.25;
    const windSideL = Math.sin(time * 2.75 - 0.7) * gust + Math.cos(time * 4.8) * 0.22;
    const windSideR = Math.sin(time * 2.75 - 1.3) * gust + Math.sin(time * 4.8 + 0.9) * 0.22;
    const windFront = Math.sin(time * 2.75 - 1.9) * gust;

    coatSkirtGroup.rotation.x = -breath * 0.018;
    coatBack.pivot.rotation.x = 0.03 + windBack * 0.085;
    coatBack.pivot.rotation.z = Math.cos(time * 2.1) * 0.025 + weightShift * 0.02;
    coatLeft.pivot.rotation.z = 0.02 + windSideL * 0.068 - weightShift * 0.025;
    coatLeft.pivot.rotation.x = Math.cos(time * 2.3) * 0.03;
    coatRight.pivot.rotation.z = -0.02 - windSideR * 0.068 - weightShift * 0.025;
    coatRight.pivot.rotation.x = Math.sin(time * 2.3 + 0.5) * 0.03;
    coatFrontLeft.pivot.rotation.x = -0.02 + windFront * 0.055;
    coatFrontLeft.pivot.rotation.z = windSideL * 0.032;
    coatFrontRight.pivot.rotation.x = -0.02 - windFront * 0.055;
    coatFrontRight.pivot.rotation.z = -windSideR * 0.032;

    antennaPivot.rotation.x = windBack * 0.09 + Math.sin(time * 7.2) * 0.02;
    antennaPivot.rotation.z = Math.cos(time * 2.4) * 0.06;

    geigerGroup.rotation.z = -0.14 - weightShift * 0.045 + Math.sin(time * 2.6) * 0.015;

    // 5. Goggle glow pulse + Geiger dial & rad-baton organic harmonic flicker
    const auraPulse = 0.5 + 0.5 * (Math.sin(time * 2.6) * 0.72 + Math.sin(time * 5.2 + 0.4) * 0.28);
    matGoggleGlow.emissiveIntensity = 1.25 + auraPulse * 0.78;

    const geigerFlicker = 0.5 + 0.5 * Math.sin(time * 7.5) * Math.cos(time * 2.9);
    matGeigerDial.emissiveIntensity = 1.05 + geigerFlicker * 0.65;
    geigerDialMesh.rotation.x = Math.sin(time * 6.0) * 0.035;
    geigerNeedleMesh.rotation.x = 0.4 + Math.sin(time * 9.5) * 0.28 * geigerFlicker;

    matRadCore.emissiveIntensity = 1.15 + 0.52 * (0.5 + 0.5 * Math.sin(time * 3.9));

    // 6. Smooth layered radioactive violet/lime rune aura pulse
    groundRingGroup.rotation.y = time * 0.46;
    const outerRingScale = 1.0 + (auraPulse - 0.5) * 0.075;
    const innerRingScale = 1.0 - (auraPulse - 0.5) * 0.06;
    outerRingMesh.scale.set(outerRingScale, outerRingScale, 1);
    innerRingMesh.scale.set(innerRingScale, innerRingScale, 1);
    innerRingMesh.rotation.z = -time * 0.72;
    matRingOuter.emissiveIntensity = 1.15 + auraPulse * 0.68;
    matRingInner.emissiveIntensity = 0.9 + (1 - auraPulse) * 0.55;

    // 7. 6 Rising radioactive purple/lime ember motes spiraling around character
    for (let i = 0; i < motes.length; i++) {
      const m = motes[i];
      const life = ((time * m.speed + m.phase) % 1.0 + 1.0) % 1.0; // 0 -> 1 rising cycle
      const y = 0.12 + life * 2.02;
      const angle = m.angleOffset + time * 0.65 + life * 1.4;
      const radialDrift = m.radius + Math.sin(time * 2.0 + i) * 0.08;

      m.mesh.position.set(
        Math.cos(angle) * radialDrift,
        y,
        Math.sin(angle) * radialDrift
      );
      m.mesh.rotation.set(time * m.spinSpeed, time * m.spinSpeed * 0.7, 0);

      // Smooth fade-in at bottom and fade-out near top via scale envelope
      const envelope = Math.sin(life * Math.PI);
      const pulse = 0.8 + 0.35 * Math.sin(time * 5.0 + i * 1.7);
      const s = Math.max(0.001, m.baseScale * envelope * pulse);
      m.mesh.scale.set(s, s * 1.25, s);
    }
  }

  // Initialize pose at t = 0
  update(0);

  return { group, update };
}
