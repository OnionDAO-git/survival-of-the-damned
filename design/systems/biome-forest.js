// Map Agent 4: Forest / Wildlands Polish + Animated Dinosaurs & Sabretooths
// Zero imports. Exports buildForestBiome(THREE, scene, terrainHeight) -> { group, update(t) }

export function buildForestBiome(THREE, scene, terrainHeight) {
  const group = new THREE.Group();
  group.name = 'biome-forest';

  const sampleY = typeof terrainHeight === 'function' ? terrainHeight : () => 0;

  // Deterministic pseudo-random helper so placements are consistent across reloads
  function seeded(seed) {
    let s = seed % 2147483647;
    if (s <= 0) s += 2147483646;
    return () => {
      s = (s * 16807) % 2147483647;
      return (s - 1) / 2147483646;
    };
  }
  const rand = seeded(4049);

  // Helper to create flat-shaded low-poly RuneScape-style material
  function flatMat(color, opts = {}) {
    return new THREE.MeshStandardMaterial({
      color,
      roughness: opts.roughness !== undefined ? opts.roughness : 0.82,
      metalness: opts.metalness !== undefined ? opts.metalness : 0.06,
      flatShading: true,
      emissive: opts.emissive !== undefined ? opts.emissive : 0x000000,
      emissiveIntensity: opts.emissiveIntensity !== undefined ? opts.emissiveIntensity : 0
    });
  }

  function makeMesh(geo, mat, cast = true, receive = true) {
    const m = new THREE.Mesh(geo, mat);
    m.castShadow = cast;
    m.receiveShadow = receive;
    return m;
  }

  // ---------------------------------------------------------------------------
  // 1. PROCEDURAL LOW-POLY RAPTORS (3 bipedal dinos circling the Doric Temple)
  // ---------------------------------------------------------------------------
  const raptorPalettes = [
    { body: 0x1e6b43, belly: 0xc99c49, stripe: 0x123d28, ridge: 0xd9a441, claw: 0x1d1b18, eye: 0xffc83d },
    { body: 0x267a48, belly: 0xd4a957, stripe: 0x174a2e, ridge: 0xb8862d, claw: 0x1d1b18, eye: 0xffe066 },
    { body: 0x2d6a3e, belly: 0xc48b3b, stripe: 0x193822, ridge: 0xe09f3e, claw: 0x1d1b18, eye: 0xffb703 }
  ];

  function createRaptor(palette, scale = 1.0) {
    const root = new THREE.Group();
    const rig = new THREE.Group();
    root.add(rig);

    const bodyMat = flatMat(palette.body, { roughness: 0.78 });
    const bellyMat = flatMat(palette.belly, { roughness: 0.85 });
    const stripeMat = flatMat(palette.stripe, { roughness: 0.8 });
    const ridgeMat = flatMat(palette.ridge, { roughness: 0.72 });
    const clawMat = flatMat(palette.claw, { roughness: 0.55 });
    const teethMat = flatMat(0xf5f1e6, { roughness: 0.45 });
    const eyeMat = flatMat(palette.eye, {
      roughness: 0.25,
      emissive: palette.eye,
      emissiveIntensity: 0.9
    });

    // Pelvis / torso pivot at hip height (~1.05 units above ground)
    const torsoPivot = new THREE.Group();
    torsoPivot.position.set(0, 1.08, 0);
    rig.add(torsoPivot);

    // Hunched main torso (elongated low-poly diamond/box)
    const torso = makeMesh(new THREE.BoxGeometry(0.58, 0.54, 1.18), bodyMat);
    torso.position.set(0, 0.08, 0.08);
    torso.rotation.x = 0.18;
    torsoPivot.add(torso);

    // Ochre underbelly plate
    const belly = makeMesh(new THREE.BoxGeometry(0.46, 0.18, 1.04), bellyMat);
    belly.position.set(0, -0.14, 0.08);
    belly.rotation.x = 0.18;
    torsoPivot.add(belly);

    // Chest hump & stripes
    const chest = makeMesh(new THREE.BoxGeometry(0.52, 0.44, 0.46), bodyMat);
    chest.position.set(0, 0.16, 0.62);
    chest.rotation.x = 0.28;
    torsoPivot.add(chest);

    for (let i = 0; i < 3; i++) {
      const stripe = makeMesh(new THREE.BoxGeometry(0.61, 0.12, 0.16), stripeMat);
      stripe.position.set(0, 0.22 - i * 0.03, 0.36 - i * 0.32);
      stripe.rotation.x = 0.18;
      torsoPivot.add(stripe);

      const spine = makeMesh(new THREE.ConeGeometry(0.06, 0.22, 4), ridgeMat);
      spine.position.set(0, 0.42 - i * 0.03, 0.42 - i * 0.34);
      spine.rotation.x = -0.35;
      torsoPivot.add(spine);
    }

    // Neck + Head Assembly (snapping jaw)
    const neckPivot = new THREE.Group();
    neckPivot.position.set(0, 0.24, 0.72);
    torsoPivot.add(neckPivot);

    const neck = makeMesh(new THREE.BoxGeometry(0.32, 0.34, 0.56), bodyMat);
    neck.position.set(0, 0.16, 0.18);
    neck.rotation.x = -0.58;
    neckPivot.add(neck);

    const throat = makeMesh(new THREE.BoxGeometry(0.24, 0.14, 0.48), bellyMat);
    throat.position.set(0, 0.04, 0.22);
    throat.rotation.x = -0.58;
    neckPivot.add(throat);

    const headPivot = new THREE.Group();
    headPivot.position.set(0, 0.34, 0.38);
    neckPivot.add(headPivot);

    // Cranium + upper snout
    const skull = makeMesh(new THREE.BoxGeometry(0.36, 0.32, 0.42), bodyMat);
    skull.position.set(0, 0.04, 0.14);
    headPivot.add(skull);

    const snout = makeMesh(new THREE.BoxGeometry(0.26, 0.2, 0.5), bodyMat);
    snout.position.set(0, 0.02, 0.52);
    headPivot.add(snout);

    // Crest feathers / ridges on head
    for (let i = 0; i < 2; i++) {
      const crest = makeMesh(new THREE.ConeGeometry(0.045, 0.2, 4), ridgeMat);
      crest.position.set(0, 0.22, 0.06 - i * 0.14);
      crest.rotation.x = -0.65;
      headPivot.add(crest);
    }

    // Glowing eyes
    [-1, 1].forEach((side) => {
      const eye = makeMesh(new THREE.BoxGeometry(0.06, 0.08, 0.09), eyeMat, false, false);
      eye.position.set(side * 0.175, 0.09, 0.26);
      headPivot.add(eye);
    });

    // Upper teeth
    for (let i = 0; i < 3; i++) {
      [-1, 1].forEach((side) => {
        const tooth = makeMesh(new THREE.ConeGeometry(0.024, 0.08, 3), teethMat, false, false);
        tooth.position.set(side * 0.095, -0.09, 0.38 + i * 0.14);
        tooth.rotation.x = Math.PI;
        headPivot.add(tooth);
      });
    }

    // Articulated lower jaw (snaps open/closed)
    const jawPivot = new THREE.Group();
    jawPivot.position.set(0, -0.08, 0.18);
    headPivot.add(jawPivot);

    const lowerJaw = makeMesh(new THREE.BoxGeometry(0.24, 0.12, 0.56), bellyMat);
    lowerJaw.position.set(0, -0.04, 0.26);
    jawPivot.add(lowerJaw);

    for (let i = 0; i < 2; i++) {
      [-1, 1].forEach((side) => {
        const tooth = makeMesh(new THREE.ConeGeometry(0.022, 0.07, 3), teethMat, false, false);
        tooth.position.set(side * 0.085, 0.04, 0.24 + i * 0.16);
        jawPivot.add(tooth);
      });
    }

    // Tucked Raptor Forearms with claws
    const arms = [];
    [-1, 1].forEach((side) => {
      const armPivot = new THREE.Group();
      armPivot.position.set(side * 0.3, -0.02, 0.62);
      torsoPivot.add(armPivot);

      const upperArm = makeMesh(new THREE.BoxGeometry(0.11, 0.28, 0.12), bodyMat);
      upperArm.position.set(0, -0.1, 0.06);
      upperArm.rotation.x = 0.55;
      armPivot.add(upperArm);

      const foreArm = makeMesh(new THREE.BoxGeometry(0.09, 0.24, 0.1), bellyMat);
      foreArm.position.set(0, -0.22, 0.2);
      foreArm.rotation.x = -0.65;
      armPivot.add(foreArm);

      const claw = makeMesh(new THREE.ConeGeometry(0.035, 0.14, 3), clawMat);
      claw.position.set(0, -0.31, 0.29);
      claw.rotation.x = 1.9;
      armPivot.add(claw);

      arms.push(armPivot);
    });

    // Long Articulated Balancing Tail (3 segments)
    const tailBase = new THREE.Group();
    tailBase.position.set(0, 0.06, -0.5);
    torsoPivot.add(tailBase);

    const t1 = makeMesh(new THREE.BoxGeometry(0.36, 0.34, 0.72), bodyMat);
    t1.position.set(0, 0.0, -0.32);
    tailBase.add(t1);

    const tailMid = new THREE.Group();
    tailMid.position.set(0, 0.02, -0.66);
    tailBase.add(tailMid);

    const t2 = makeMesh(new THREE.BoxGeometry(0.24, 0.22, 0.78), bodyMat);
    t2.position.set(0, 0, -0.36);
    tailMid.add(t2);

    const t2Stripe = makeMesh(new THREE.BoxGeometry(0.26, 0.1, 0.26), stripeMat);
    t2Stripe.position.set(0, 0.08, -0.36);
    tailMid.add(t2Stripe);

    const tailTip = new THREE.Group();
    tailTip.position.set(0, 0.01, -0.74);
    tailMid.add(tailTip);

    const t3 = makeMesh(new THREE.ConeGeometry(0.12, 0.88, 4), ridgeMat);
    t3.rotation.x = -Math.PI / 2;
    t3.position.set(0, 0, -0.42);
    tailTip.add(t3);

    // Articulated Bipedal Stride Legs (thigh -> knee -> shin -> sickle claw foot)
    const legs = [];
    [-1, 1].forEach((side) => {
      const hipPivot = new THREE.Group();
      hipPivot.position.set(side * 0.34, 1.02, -0.06);
      rig.add(hipPivot);

      const thigh = makeMesh(new THREE.BoxGeometry(0.24, 0.56, 0.34), bodyMat);
      thigh.position.set(0, -0.22, 0.04);
      thigh.rotation.x = -0.22;
      hipPivot.add(thigh);

      const kneePivot = new THREE.Group();
      kneePivot.position.set(0, -0.46, 0.12);
      hipPivot.add(kneePivot);

      const shin = makeMesh(new THREE.BoxGeometry(0.15, 0.56, 0.17), bellyMat);
      shin.position.set(0, -0.24, -0.08);
      shin.rotation.x = 0.35;
      kneePivot.add(shin);

      const foot = makeMesh(new THREE.BoxGeometry(0.2, 0.1, 0.36), bodyMat);
      foot.position.set(0, -0.5, 0.02);
      kneePivot.add(foot);

      // Iconic curved raptor sickle claw
      const sickle = makeMesh(new THREE.ConeGeometry(0.045, 0.22, 4), clawMat);
      sickle.position.set(-side * 0.06, -0.46, 0.22);
      sickle.rotation.x = 1.35;
      kneePivot.add(sickle);

      legs.push({ hipPivot, kneePivot, side });
    });

    rig.scale.setScalar(scale);

    return {
      root,
      rig,
      torsoPivot,
      neckPivot,
      headPivot,
      jawPivot,
      arms,
      tailBase,
      tailMid,
      tailTip,
      legs
    };
  }

  // 3 Raptors circling the Doric Temple at (-42, 6), strictly within x:-26..-50, z:-14..14
  const raptorConfigs = [
    { cx: -42.0, cz: 6.0, rx: 6.2, rz: 5.5, speed: 0.44, phase: 0.0, wobble: 0.45, scale: 1.12, palette: raptorPalettes[0] },
    { cx: -42.0, cz: 6.0, rx: 7.0, rz: 6.1, speed: 0.44, phase: 2.1, wobble: 0.35, scale: 1.0, palette: raptorPalettes[1] },
    { cx: -42.0, cz: 6.0, rx: 5.4, rz: 5.0, speed: 0.47, phase: 4.2, wobble: 0.3, scale: 0.94, palette: raptorPalettes[2] }
  ];

  const raptors = raptorConfigs.map((cfg) => {
    const model = createRaptor(cfg.palette, cfg.scale);
    group.add(model.root);
    return { cfg, model };
  });

  // ---------------------------------------------------------------------------
  // 2. PROCEDURAL LOW-POLY SABRETOOTHS (2 big cats stalking near Lookout Tower)
  // ---------------------------------------------------------------------------
  const sabrePalettes = [
    { fur: 0xc98a3e, belly: 0xead4a8, stripe: 0x4a2e16, mane: 0xa66b28, nose: 0x2b1d15, eye: 0x86efac },
    { fur: 0xb87832, belly: 0xe3c998, stripe: 0x3b2210, mane: 0x8f571e, nose: 0x241710, eye: 0xfde047 }
  ];

  function createSabretooth(palette, scale = 1.0) {
    const root = new THREE.Group();
    const rig = new THREE.Group();
    root.add(rig);

    const furMat = flatMat(palette.fur, { roughness: 0.84 });
    const bellyMat = flatMat(palette.belly, { roughness: 0.88 });
    const stripeMat = flatMat(palette.stripe, { roughness: 0.85 });
    const maneMat = flatMat(palette.mane, { roughness: 0.86 });
    const noseMat = flatMat(palette.nose, { roughness: 0.6 });
    const fangMat = flatMat(0xfaf8f2, { roughness: 0.32, metalness: 0.08 });
    const eyeMat = flatMat(palette.eye, {
      roughness: 0.2,
      emissive: palette.eye,
      emissiveIntensity: 0.85
    });

    // Body pivot at stalking shoulder height (~0.84 units above ground)
    const bodyPivot = new THREE.Group();
    bodyPivot.position.set(0, 0.84, 0);
    rig.add(bodyPivot);

    // Muscular low stalking shoulders (broader & taller than hindquarters)
    const shoulders = makeMesh(new THREE.BoxGeometry(0.76, 0.64, 0.72), maneMat);
    shoulders.position.set(0, 0.06, 0.44);
    bodyPivot.add(shoulders);

    // Mid-torso + hindquarters (tapered feline waist)
    const torso = makeMesh(new THREE.BoxGeometry(0.62, 0.52, 0.88), furMat);
    torso.position.set(0, 0.0, -0.2);
    bodyPivot.add(torso);

    const rump = makeMesh(new THREE.BoxGeometry(0.56, 0.48, 0.44), furMat);
    rump.position.set(0, -0.02, -0.68);
    bodyPivot.add(rump);

    // Cream chest & underbelly
    const belly = makeMesh(new THREE.BoxGeometry(0.52, 0.16, 1.32), bellyMat);
    belly.position.set(0, -0.24, 0.08);
    bodyPivot.add(belly);

    // Tawny tiger stripes along back & flanks
    for (let i = 0; i < 4; i++) {
      const stripe = makeMesh(new THREE.BoxGeometry(0.66, 0.26, 0.12), stripeMat);
      stripe.position.set(0, 0.14, 0.42 - i * 0.32);
      bodyPivot.add(stripe);
    }

    // Head Pivot (held low in stalking posture)
    const headPivot = new THREE.Group();
    headPivot.position.set(0, 0.12, 0.86);
    bodyPivot.add(headPivot);

    const cranium = makeMesh(new THREE.BoxGeometry(0.56, 0.46, 0.52), furMat);
    cranium.position.set(0, 0.04, 0.18);
    headPivot.add(cranium);

    // Ruff / cheek tufts
    const ruff = makeMesh(new THREE.BoxGeometry(0.64, 0.34, 0.24), maneMat);
    ruff.position.set(0, 0.0, 0.04);
    headPivot.add(ruff);

    // Broad feline muzzle
    const muzzle = makeMesh(new THREE.BoxGeometry(0.36, 0.26, 0.32), bellyMat);
    muzzle.position.set(0, -0.04, 0.52);
    headPivot.add(muzzle);

    const nose = makeMesh(new THREE.BoxGeometry(0.16, 0.1, 0.08), noseMat);
    nose.position.set(0, 0.03, 0.68);
    headPivot.add(nose);

    // Pointed feline ears
    [-1, 1].forEach((side) => {
      const ear = makeMesh(new THREE.ConeGeometry(0.1, 0.2, 4), furMat);
      ear.position.set(side * 0.21, 0.32, 0.12);
      ear.rotation.z = -side * 0.2;
      headPivot.add(ear);

      const eye = makeMesh(new THREE.BoxGeometry(0.08, 0.07, 0.06), eyeMat, false, false);
      eye.position.set(side * 0.19, 0.1, 0.44);
      headPivot.add(eye);
    });

    // Lower jaw
    const jawPivot = new THREE.Group();
    jawPivot.position.set(0, -0.14, 0.32);
    headPivot.add(jawPivot);

    const lowerJaw = makeMesh(new THREE.BoxGeometry(0.28, 0.12, 0.32), bellyMat);
    lowerJaw.position.set(0, -0.02, 0.16);
    jawPivot.add(lowerJaw);

    // PROMINENT IVORY-WHITE SABRE FANGS (signature silhouette!)
    [-1, 1].forEach((side) => {
      const fangUpper = makeMesh(new THREE.ConeGeometry(0.052, 0.42, 5), fangMat);
      fangUpper.position.set(side * 0.125, -0.26, 0.58);
      fangUpper.rotation.x = Math.PI + 0.12;
      headPivot.add(fangUpper);
    });

    // Muscular bobbed Sabretooth tail
    const tailPivot = new THREE.Group();
    tailPivot.position.set(0, 0.06, -0.88);
    bodyPivot.add(tailPivot);

    const tailSeg1 = makeMesh(new THREE.BoxGeometry(0.16, 0.16, 0.44), furMat);
    tailSeg1.position.set(0, -0.06, -0.2);
    tailSeg1.rotation.x = -0.35;
    tailPivot.add(tailSeg1);

    const tailTip = makeMesh(new THREE.BoxGeometry(0.14, 0.14, 0.22), stripeMat);
    tailTip.position.set(0, -0.16, -0.46);
    tailTip.rotation.x = -0.15;
    tailPivot.add(tailTip);

    // 4 Articulated Prowling Legs (front pair + back pair)
    const legs = [];
    const legSpecs = [
      { key: 'fl', x: -0.3, z: 0.52, isFront: true, phase: 0 },
      { key: 'fr', x: 0.3, z: 0.52, isFront: true, phase: Math.PI },
      { key: 'bl', x: -0.26, z: -0.64, isFront: false, phase: Math.PI },
      { key: 'br', x: 0.26, z: -0.64, isFront: false, phase: 0 }
    ];

    legSpecs.forEach((spec) => {
      const upperPivot = new THREE.Group();
      upperPivot.position.set(spec.x, 0.78, spec.z);
      rig.add(upperPivot);

      const upperMesh = makeMesh(
        new THREE.BoxGeometry(spec.isFront ? 0.24 : 0.22, 0.44, spec.isFront ? 0.26 : 0.28),
        furMat
      );
      upperMesh.position.set(0, -0.18, 0);
      upperPivot.add(upperMesh);

      const lowerPivot = new THREE.Group();
      lowerPivot.position.set(0, -0.38, 0);
      upperPivot.add(lowerPivot);

      const lowerMesh = makeMesh(new THREE.BoxGeometry(0.18, 0.36, 0.18), furMat);
      lowerMesh.position.set(0, -0.16, 0.02);
      lowerPivot.add(lowerMesh);

      const paw = makeMesh(new THREE.BoxGeometry(0.22, 0.1, 0.28), bellyMat);
      paw.position.set(0, -0.35, 0.06);
      lowerPivot.add(paw);

      legs.push({ ...spec, upperPivot, lowerPivot });
    });

    rig.scale.setScalar(scale);

    return {
      root,
      rig,
      bodyPivot,
      headPivot,
      jawPivot,
      tailPivot,
      legs
    };
  }

  // 2 Sabretooths stalking near the Lookout Tower at (-31, -8), strictly within x:-26..-50, z:-14..14
  const sabreConfigs = [
    { cx: -32.2, cz: -7.6, rx: 4.8, rz: 4.4, speed: 0.27, phase: 0.4, wobble: 0.4, scale: 1.12, palette: sabrePalettes[0] },
    { cx: -32.2, cz: -7.6, rx: 5.5, rz: 4.9, speed: -0.24, phase: 3.6, wobble: 0.35, scale: 1.04, palette: sabrePalettes[1] }
  ];

  const sabretooths = sabreConfigs.map((cfg) => {
    const model = createSabretooth(cfg.palette, cfg.scale);
    group.add(model.root);
    return { cfg, model };
  });

  // ---------------------------------------------------------------------------
  // 3. LOW-POLY MOSSY BOULDER CLUSTERS (grounded on terrainHeight)
  // ---------------------------------------------------------------------------
  const boulderGroup = new THREE.Group();
  boulderGroup.name = 'forest-mossy-boulders';
  group.add(boulderGroup);

  const rockMatDark = flatMat(0x4b555c, { roughness: 0.92 });
  const rockMatMid = flatMat(0x636e73, { roughness: 0.9 });
  const mossMatBright = flatMat(0x3a8c4a, { roughness: 0.85 });
  const mossMatDeep = flatMat(0x286637, { roughness: 0.88 });
  const shroomGlowMat = flatMat(0x4ade80, {
    roughness: 0.4,
    emissive: 0x22c55e,
    emissiveIntensity: 0.95
  });
  const stemMat = flatMat(0xd6d3c4, { roughness: 0.85 });

  const rockGeos = [
    new THREE.DodecahedronGeometry(1.0, 0),
    new THREE.IcosahedronGeometry(1.0, 0)
  ];

  // Placed across West Forest (x: -26..-50, z: -14..14), framing landmarks & trails
  const boulderClusters = [
    { x: -35.2, z: 10.5, scale: 1.25 },
    { x: -48.2, z: 11.2, scale: 1.35 },
    { x: -48.6, z: -0.8, scale: 1.15 },
    { x: -44.2, z: -8.6, scale: 1.3 },
    { x: -38.8, z: -11.8, scale: 1.1 },
    { x: -27.6, z: -12.2, scale: 1.05 },
    { x: -27.4, z: 2.2, scale: 1.2 },
    { x: -32.0, z: 11.8, scale: 1.15 },
    { x: -38.5, z: -1.8, scale: 1.0 },
    { x: -46.8, z: 3.4, scale: 0.95 }
  ];

  boulderClusters.forEach((cl, idx) => {
    const cluster = new THREE.Group();
    const count = 2 + (idx % 3); // 2 to 4 rocks per cluster

    for (let i = 0; i < count; i++) {
      const ang = (i / count) * Math.PI * 2 + rand() * 0.9;
      const dist = i === 0 ? 0 : 0.7 + rand() * 1.15;
      const rx = cl.x + Math.cos(ang) * dist;
      const rz = cl.z + Math.sin(ang) * dist;
      const ry = sampleY(rx, rz);

      const s = cl.scale * (i === 0 ? 1.0 : 0.45 + rand() * 0.45);
      const sx = s * (0.85 + rand() * 0.45);
      const sy = s * (0.55 + rand() * 0.35);
      const sz = s * (0.85 + rand() * 0.45);

      const rock = makeMesh(rockGeos[(idx + i) % rockGeos.length], i % 2 === 0 ? rockMatDark : rockMatMid);
      rock.scale.set(sx, sy, sz);
      rock.rotation.set(rand() * 0.4, rand() * Math.PI * 2, rand() * 0.4);
      rock.position.set(rx, ry + sy * 0.32, rz);
      cluster.add(rock);

      // Low-poly moss cap perched on top of boulder
      const mossCap = makeMesh(
        new THREE.DodecahedronGeometry(0.92, 0),
        (idx + i) % 2 === 0 ? mossMatBright : mossMatDeep,
        false,
        true
      );
      mossCap.scale.set(sx * 0.88, sy * 0.36, sz * 0.88);
      mossCap.rotation.y = rand() * Math.PI;
      mossCap.position.set(rx, ry + sy * 0.72, rz);
      cluster.add(mossCap);
    }

    // Add 1-2 glowing emerald wildlands mushrooms next to each cluster
    const shroomCount = 1 + (idx % 2);
    for (let m = 0; m < shroomCount; m++) {
      const ma = rand() * Math.PI * 2;
      const md = 0.95 + rand() * 0.9;
      const mx = cl.x + Math.cos(ma) * md;
      const mz = cl.z + Math.sin(ma) * md;
      const my = sampleY(mx, mz);

      const shroom = new THREE.Group();
      shroom.position.set(mx, my, mz);

      const stem = makeMesh(new THREE.CylinderGeometry(0.04, 0.06, 0.24, 5), stemMat, false, false);
      stem.position.y = 0.12;
      shroom.add(stem);

      const cap = makeMesh(new THREE.ConeGeometry(0.18, 0.15, 6), shroomGlowMat, false, false);
      cap.position.y = 0.26;
      shroom.add(cap);

      cluster.add(shroom);
    }

    boulderGroup.add(cluster);
  });

  // ---------------------------------------------------------------------------
  // 4. GLOWING EMERALD FIREFLY MOTES (floating across West Forest)
  // ---------------------------------------------------------------------------
  const fireflyCount = 85;
  const fireflyBase = [];
  const fireflyPositions = new Float32Array(fireflyCount * 3);
  const fireflyColors = new Float32Array(fireflyCount * 3);

  const cBright = new THREE.Color(0x4ade80);
  const cMint = new THREE.Color(0x86efac);
  const cLime = new THREE.Color(0xa3e635);
  const paletteF = [cBright, cMint, cLime];

  for (let i = 0; i < fireflyCount; i++) {
    const fx = -26.5 - rand() * 23.0; // -26.5 .. -49.5
    const fz = -13.5 + rand() * 27.0; // -13.5 .. 13.5
    const groundY = sampleY(fx, fz);
    const baseHeight = 0.8 + rand() * 4.2;

    fireflyBase.push({
      x: fx,
      z: fz,
      groundY,
      baseHeight,
      phase: rand() * Math.PI * 2,
      speed: 0.55 + rand() * 0.95,
      driftX: 0.35 + rand() * 0.85,
      driftZ: 0.35 + rand() * 0.85,
      baseColor: paletteF[i % paletteF.length].clone()
    });

    fireflyPositions[i * 3] = fx;
    fireflyPositions[i * 3 + 1] = groundY + baseHeight;
    fireflyPositions[i * 3 + 2] = fz;

    fireflyColors[i * 3] = fireflyBase[i].baseColor.r;
    fireflyColors[i * 3 + 1] = fireflyBase[i].baseColor.g;
    fireflyColors[i * 3 + 2] = fireflyBase[i].baseColor.b;
  }

  const fireflyGeo = new THREE.BufferGeometry();
  fireflyGeo.setAttribute('position', new THREE.BufferAttribute(fireflyPositions, 3));
  fireflyGeo.setAttribute('color', new THREE.BufferAttribute(fireflyColors, 3));

  // Optional soft radial glow sprite if running in a browser DOM
  let fireflyMap = null;
  if (typeof document !== 'undefined' && document.createElement) {
    const canvas = document.createElement('canvas');
    canvas.width = 64;
    canvas.height = 64;
    const ctx = canvas.getContext('2d');
    if (ctx) {
      const grad = ctx.createRadialGradient(32, 32, 2, 32, 32, 30);
      grad.addColorStop(0, 'rgba(255, 255, 255, 1)');
      grad.addColorStop(0.3, 'rgba(134, 239, 172, 0.85)');
      grad.addColorStop(0.7, 'rgba(34, 197, 94, 0.25)');
      grad.addColorStop(1, 'rgba(34, 197, 94, 0)');
      ctx.fillStyle = grad;
      ctx.fillRect(0, 0, 64, 64);
      fireflyMap = new THREE.CanvasTexture(canvas);
    }
  }

  const fireflyMat = new THREE.PointsMaterial({
    size: fireflyMap ? 0.95 : 0.42,
    map: fireflyMap || undefined,
    vertexColors: true,
    transparent: true,
    opacity: 0.92,
    blending: THREE.AdditiveBlending,
    depthWrite: false
  });

  const fireflies = new THREE.Points(fireflyGeo, fireflyMat);
  fireflies.name = 'forest-emerald-fireflies';
  group.add(fireflies);

  scene.add(group);

  // ---------------------------------------------------------------------------
  // 5. PATROL CURVE + ANIMATION UPDATE(t)
  // ---------------------------------------------------------------------------
  function wrapAngle(a) {
    let r = (a + Math.PI) % (Math.PI * 2);
    if (r < 0) r += Math.PI * 2;
    return r - Math.PI;
  }

  function evalPatrol(cfg, angle) {
    const x = cfg.cx + Math.cos(angle) * cfg.rx + Math.sin(angle * 2) * cfg.wobble;
    const z = cfg.cz + Math.sin(angle) * cfg.rz + Math.cos(angle * 2) * (cfg.wobble * 0.7);
    const dx = -Math.sin(angle) * cfg.rx + Math.cos(angle * 2) * cfg.wobble * 2;
    const dz = Math.cos(angle) * cfg.rz - Math.sin(angle * 2) * (cfg.wobble * 0.7) * 2;
    const dirSign = cfg.speed >= 0 ? 1 : -1;
    return { x, z, dx: dx * dirSign, dz: dz * dirSign };
  }

  function evalPatrolTurnRate(cfg, angle) {
    const dirSign = cfg.speed >= 0 ? 1 : -1;
    const eps = 0.08 * dirSign;
    const pPrev = evalPatrol(cfg, angle - eps);
    const pNext = evalPatrol(cfg, angle + eps);
    const hPrev = Math.atan2(pPrev.dx, pPrev.dz);
    const hNext = Math.atan2(pNext.dx, pNext.dz);
    return wrapAngle(hNext - hPrev) / 0.16;
  }

  function update(t) {
    const time = typeof t === 'number' ? t : 0;

    // --- Animate 3 Raptors circling the Doric Temple ---
    for (let i = 0; i < raptors.length; i++) {
      const { cfg, model } = raptors[i];
      // Organic speed modulation (natural hunting surges & pacing)
      const w1 = 0.72 + i * 0.09;
      const w2 = 1.62 + i * 0.13;
      const p1 = cfg.phase * 1.1;
      const p2 = cfg.phase * 1.9 + 0.7;
      const a1 = 0.18;
      const a2 = 0.08;
      const speedMod = 1 + a1 * Math.cos(w1 * time + p1) + a2 * Math.cos(w2 * time + p2);
      const warpedTime =
        time +
        (a1 / w1) * Math.sin(w1 * time + p1) +
        (a2 / w2) * Math.sin(w2 * time + p2);

      const angle = warpedTime * cfg.speed + cfg.phase;
      const p = evalPatrol(cfg, angle);
      const groundY = sampleY(p.x, p.z);

      // Smooth turn banking & look-ahead
      const turnRate = evalPatrolTurnRate(cfg, angle);
      const bank = -Math.tanh(turnRate * 0.55) * 0.24;
      const turnLook = Math.tanh(turnRate * 0.5) * 0.22;

      // Stride cycle coupled to instantaneous speed
      const stride = warpedTime * 6.8 + cfg.phase * 1.7;
      const strideAmp = 0.88 + (speedMod - 1) * 0.45;
      const bob = Math.abs(Math.sin(stride)) * 0.14 * strideAmp;

      model.root.position.set(p.x, groundY + bob * 0.35, p.z);
      model.root.rotation.y = Math.atan2(p.dx, p.dz);

      // Terrain slope pitch & smooth banking into turns
      const stepLen = Math.hypot(p.dx, p.dz) || 1;
      const fwdY = sampleY(p.x + (p.dx / stepLen) * 0.7, p.z + (p.dz / stepLen) * 0.7);
      const slopePitch = Math.atan2(groundY - fwdY, 0.7) * 0.55;
      model.rig.rotation.x = slopePitch + (speedMod - 1) * 0.12;
      model.rig.rotation.z = bank;

      // Hunched torso bob, pitch & rhythmic lateral sway
      model.torsoPivot.position.y = 1.08 + Math.sin(stride * 2) * 0.05 * strideAmp;
      model.torsoPivot.rotation.x = 0.06 + Math.sin(stride * 2) * 0.045 + (speedMod - 1) * 0.1;
      model.torsoPivot.rotation.y = Math.sin(stride) * 0.055;
      model.torsoPivot.rotation.z = Math.sin(stride) * 0.065;

      // Neck & head pitch/sway + alert scanning + snapping jaw
      model.neckPivot.rotation.x = Math.sin(stride * 2 - 0.6) * 0.08 - (speedMod - 1) * 0.06;
      model.neckPivot.rotation.y = turnLook * 0.45 + Math.sin(time * 1.2 + cfg.phase) * 0.07;
      model.headPivot.rotation.y = turnLook * 0.55 + Math.sin(time * 1.85 + cfg.phase) * 0.18;
      model.headPivot.rotation.x = -0.03 + Math.sin(stride * 2 - 1.1) * 0.05 + Math.sin(time * 1.1 + i) * 0.04;
      model.headPivot.rotation.z = -bank * 0.35 + Math.sin(time * 1.4 + cfg.phase) * 0.05;
      // Periodic aggressive jaw snap
      const snapWave = Math.max(0, Math.sin(time * 3.1 + i * 2.1));
      model.jawPivot.rotation.x = Math.pow(snapWave, 3) * 0.48 + 0.04;

      // Forearm bob
      model.arms[0].rotation.x = Math.sin(stride) * 0.22 * strideAmp;
      model.arms[1].rotation.x = -Math.sin(stride) * 0.22 * strideAmp;

      // Articulated bipedal legs
      for (let l = 0; l < model.legs.length; l++) {
        const leg = model.legs[l];
        const phaseOffset = l === 0 ? 0 : Math.PI;
        const s = Math.sin(stride + phaseOffset);
        const c = Math.cos(stride + phaseOffset);
        leg.hipPivot.rotation.x = s * 0.68 * strideAmp;
        leg.kneePivot.rotation.x = Math.max(0, -c) * 0.75 * strideAmp - 0.12;
      }

      // Long balancing tail whip/sway trailing into turns
      const tailCurveBias = Math.tanh(turnRate * 0.45) * 0.18;
      model.tailBase.rotation.y = tailCurveBias + Math.sin(stride - 0.4) * 0.24;
      model.tailBase.rotation.x = Math.sin(stride * 2) * 0.06 - (speedMod - 1) * 0.08;
      model.tailMid.rotation.y = tailCurveBias * 0.8 + Math.sin(stride - 1.1) * 0.28;
      model.tailTip.rotation.y = tailCurveBias * 0.6 + Math.sin(stride - 1.8) * 0.34;
    }

    // --- Animate 2 Sabretooths stalking near the Lookout Tower ---
    for (let i = 0; i < sabretooths.length; i++) {
      const { cfg, model } = sabretooths[i];
      // Stealthy stalking speed modulation (tense slowdowns & purposeful strides)
      const w1 = 0.54 + i * 0.08;
      const w2 = 1.24 + i * 0.11;
      const p1 = cfg.phase * 0.9;
      const p2 = cfg.phase * 1.6 + 1.1;
      const a1 = 0.22;
      const a2 = 0.09;
      const speedMod = 1 + a1 * Math.cos(w1 * time + p1) + a2 * Math.cos(w2 * time + p2);
      const warpedTime =
        time +
        (a1 / w1) * Math.sin(w1 * time + p1) +
        (a2 / w2) * Math.sin(w2 * time + p2);

      const angle = warpedTime * cfg.speed + cfg.phase;
      const p = evalPatrol(cfg, angle);
      const groundY = sampleY(p.x, p.z);

      // Smooth feline banking & turn look-ahead
      const turnRate = evalPatrolTurnRate(cfg, angle);
      const bank = -Math.tanh(turnRate * 0.45) * 0.16;
      const turnLook = Math.tanh(turnRate * 0.45) * 0.2;

      // Low prowling quadrupedal stride coupled to instantaneous speed
      const stride = warpedTime * 4.4 + cfg.phase * 1.3;
      const strideAmp = 0.9 + (speedMod - 1) * 0.4;
      const prowlBob = Math.sin(stride * 2) * 0.045 * strideAmp;

      model.root.position.set(p.x, groundY, p.z);
      model.root.rotation.y = Math.atan2(p.dx, p.dz);

      // Subtle terrain slope pitch & smooth banking into turns
      const stepLen = Math.hypot(p.dx, p.dz) || 1;
      const fwdY = sampleY(p.x + (p.dx / stepLen) * 0.8, p.z + (p.dz / stepLen) * 0.8);
      model.rig.rotation.x = Math.atan2(groundY - fwdY, 0.8) * 0.5;
      model.rig.rotation.z = bank;

      // Low stalking shoulder roll, pitch & body undulation
      model.bodyPivot.position.y = 0.84 + prowlBob - Math.max(0, 1 - speedMod) * 0.04;
      model.bodyPivot.rotation.x = Math.sin(stride * 2 - 0.5) * 0.035 + (speedMod - 1) * 0.06;
      model.bodyPivot.rotation.z = Math.sin(stride) * 0.06;
      model.bodyPivot.rotation.y = Math.sin(stride) * 0.055 + turnLook * 0.15;

      // Head stays low and locked forward with subtle scanning, counter-roll & occasional snarl
      model.headPivot.rotation.y = turnLook * 0.85 + Math.sin(time * 1.35 + i * 2.4) * 0.16;
      model.headPivot.rotation.x = 0.08 + Math.sin(stride * 2) * 0.04 + Math.sin(time * 0.95 + i * 1.8) * 0.035;
      model.headPivot.rotation.z = -bank * 0.45 + Math.sin(time * 1.1 + i * 2.1) * 0.04;
      const snarl = Math.max(0, Math.sin(time * 1.9 + i * 3.1));
      model.jawPivot.rotation.x = Math.pow(snarl, 4) * 0.28 + 0.03;

      // Tail gentle stalking sway trailing curve
      model.tailPivot.rotation.y = Math.tanh(turnRate * 0.4) * 0.16 + Math.sin(stride * 0.85) * 0.32;
      model.tailPivot.rotation.x = Math.sin(stride * 1.7) * 0.08;

      // 4-leg diagonal prowling gait
      for (let l = 0; l < model.legs.length; l++) {
        const leg = model.legs[l];
        const s = Math.sin(stride + leg.phase);
        const lift = Math.max(0, Math.cos(stride + leg.phase));
        leg.upperPivot.rotation.x = s * (leg.isFront ? 0.48 : 0.52) * strideAmp;
        leg.lowerPivot.rotation.x = -lift * 0.55 * strideAmp;
      }
    }

    // --- Animate Glowing Emerald Firefly Motes ---
    const posArr = fireflyGeo.attributes.position.array;
    const colArr = fireflyGeo.attributes.color.array;
    for (let i = 0; i < fireflyCount; i++) {
      const f = fireflyBase[i];
      const pt = time * f.speed + f.phase;
      const x = f.x + Math.sin(pt * 0.7) * f.driftX;
      const z = f.z + Math.cos(pt * 0.6) * f.driftZ;
      const y = f.groundY + f.baseHeight + Math.sin(pt * 1.4) * 0.55;

      posArr[i * 3] = x;
      posArr[i * 3 + 1] = y;
      posArr[i * 3 + 2] = z;

      // Soft bioluminescent emerald pulse
      const pulse = 0.45 + 0.55 * (0.5 + 0.5 * Math.sin(time * 2.8 + f.phase * 2.1));
      colArr[i * 3] = f.baseColor.r * pulse;
      colArr[i * 3 + 1] = f.baseColor.g * pulse;
      colArr[i * 3 + 2] = f.baseColor.b * pulse;
    }
    fireflyGeo.attributes.position.needsUpdate = true;
    fireflyGeo.attributes.color.needsUpdate = true;
  }

  // Initialize starting pose at t = 0
  update(0);

  return { group, update };
}
