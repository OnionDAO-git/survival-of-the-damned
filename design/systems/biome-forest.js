// Map Agent 4: Forest / Wildlands Polish + Animated T-Rex, Velociraptors & Sabretooths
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

  // Shared predator tooth / claw / fang materials across creatures
  const sharedClawMat = flatMat(0x1d1b18, { roughness: 0.55 });
  const sharedTeethMat = flatMat(0xf5f1e6, { roughness: 0.45 });
  const sharedFangMat = flatMat(0xfaf8f2, { roughness: 0.32, metalness: 0.08 });

  // ---------------------------------------------------------------------------
  // 1. PROCEDURAL LOW-POLY RAPTORS (3 bipedal dinos circling the Doric Temple)
  // ---------------------------------------------------------------------------
  const raptorPalettes = [
    { body: 0x1e6b43, belly: 0xc99c49, stripe: 0x123d28, ridge: 0xd9a441, eye: 0xffc83d },
    { body: 0x267a48, belly: 0xd4a957, stripe: 0x174a2e, ridge: 0xb8862d, eye: 0xffe066 },
    { body: 0x2d6a3e, belly: 0xc48b3b, stripe: 0x193822, ridge: 0xe09f3e, eye: 0xffb703 }
  ];

  // Shared BufferGeometry set reused across all 3 Velociraptors
  const raptorGeos = {
    torso: new THREE.BoxGeometry(0.58, 0.54, 1.18),
    belly: new THREE.BoxGeometry(0.46, 0.18, 1.04),
    chest: new THREE.BoxGeometry(0.52, 0.44, 0.46),
    stripe: new THREE.BoxGeometry(0.61, 0.12, 0.16),
    spine: new THREE.ConeGeometry(0.06, 0.22, 4),
    neck: new THREE.BoxGeometry(0.32, 0.34, 0.56),
    throat: new THREE.BoxGeometry(0.24, 0.14, 0.48),
    skull: new THREE.BoxGeometry(0.36, 0.32, 0.42),
    snout: new THREE.BoxGeometry(0.26, 0.2, 0.5),
    crest: new THREE.ConeGeometry(0.045, 0.2, 4),
    eye: new THREE.BoxGeometry(0.06, 0.08, 0.09),
    upperTooth: new THREE.ConeGeometry(0.024, 0.08, 3),
    lowerJaw: new THREE.BoxGeometry(0.24, 0.12, 0.56),
    lowerTooth: new THREE.ConeGeometry(0.022, 0.07, 3),
    upperArm: new THREE.BoxGeometry(0.11, 0.28, 0.12),
    foreArm: new THREE.BoxGeometry(0.09, 0.24, 0.1),
    armClaw: new THREE.ConeGeometry(0.035, 0.14, 3),
    tail1: new THREE.BoxGeometry(0.36, 0.34, 0.72),
    tail2: new THREE.BoxGeometry(0.24, 0.22, 0.78),
    tail2Stripe: new THREE.BoxGeometry(0.26, 0.1, 0.26),
    tailTip: new THREE.ConeGeometry(0.12, 0.88, 4),
    thigh: new THREE.BoxGeometry(0.24, 0.56, 0.34),
    shin: new THREE.BoxGeometry(0.15, 0.56, 0.17),
    foot: new THREE.BoxGeometry(0.2, 0.1, 0.36),
    sickle: new THREE.ConeGeometry(0.045, 0.22, 4)
  };

  function createRaptor(palette, scale = 1.0) {
    const root = new THREE.Group();
    const rig = new THREE.Group();
    root.add(rig);

    const bodyMat = flatMat(palette.body, { roughness: 0.78 });
    const bellyMat = flatMat(palette.belly, { roughness: 0.85 });
    const stripeMat = flatMat(palette.stripe, { roughness: 0.8 });
    const ridgeMat = flatMat(palette.ridge, { roughness: 0.72 });
    const eyeMat = flatMat(palette.eye, {
      roughness: 0.25,
      emissive: palette.eye,
      emissiveIntensity: 0.9
    });

    // Pelvis / torso pivot at hip height (~1.08 units above ground)
    const torsoPivot = new THREE.Group();
    torsoPivot.position.set(0, 1.08, 0);
    rig.add(torsoPivot);

    const torso = makeMesh(raptorGeos.torso, bodyMat);
    torso.position.set(0, 0.08, 0.08);
    torso.rotation.x = 0.18;
    torsoPivot.add(torso);

    const belly = makeMesh(raptorGeos.belly, bellyMat);
    belly.position.set(0, -0.14, 0.08);
    belly.rotation.x = 0.18;
    torsoPivot.add(belly);

    const chest = makeMesh(raptorGeos.chest, bodyMat);
    chest.position.set(0, 0.16, 0.62);
    chest.rotation.x = 0.28;
    torsoPivot.add(chest);

    for (let i = 0; i < 3; i++) {
      const stripe = makeMesh(raptorGeos.stripe, stripeMat);
      stripe.position.set(0, 0.22 - i * 0.03, 0.36 - i * 0.32);
      stripe.rotation.x = 0.18;
      torsoPivot.add(stripe);

      const spine = makeMesh(raptorGeos.spine, ridgeMat);
      spine.position.set(0, 0.42 - i * 0.03, 0.42 - i * 0.34);
      spine.rotation.x = -0.35;
      torsoPivot.add(spine);
    }

    // Neck + Head Assembly (snapping jaw)
    const neckPivot = new THREE.Group();
    neckPivot.position.set(0, 0.24, 0.72);
    torsoPivot.add(neckPivot);

    const neck = makeMesh(raptorGeos.neck, bodyMat);
    neck.position.set(0, 0.16, 0.18);
    neck.rotation.x = -0.58;
    neckPivot.add(neck);

    const throat = makeMesh(raptorGeos.throat, bellyMat);
    throat.position.set(0, 0.04, 0.22);
    throat.rotation.x = -0.58;
    neckPivot.add(throat);

    const headPivot = new THREE.Group();
    headPivot.position.set(0, 0.34, 0.38);
    neckPivot.add(headPivot);

    const skull = makeMesh(raptorGeos.skull, bodyMat);
    skull.position.set(0, 0.04, 0.14);
    headPivot.add(skull);

    const snout = makeMesh(raptorGeos.snout, bodyMat);
    snout.position.set(0, 0.02, 0.52);
    headPivot.add(snout);

    for (let i = 0; i < 2; i++) {
      const crest = makeMesh(raptorGeos.crest, ridgeMat);
      crest.position.set(0, 0.22, 0.06 - i * 0.14);
      crest.rotation.x = -0.65;
      headPivot.add(crest);
    }

    [-1, 1].forEach((side) => {
      const eye = makeMesh(raptorGeos.eye, eyeMat, false, false);
      eye.position.set(side * 0.175, 0.09, 0.26);
      headPivot.add(eye);
    });

    for (let i = 0; i < 3; i++) {
      [-1, 1].forEach((side) => {
        const tooth = makeMesh(raptorGeos.upperTooth, sharedTeethMat, false, false);
        tooth.position.set(side * 0.095, -0.09, 0.38 + i * 0.14);
        tooth.rotation.x = Math.PI;
        headPivot.add(tooth);
      });
    }

    const jawPivot = new THREE.Group();
    jawPivot.position.set(0, -0.08, 0.18);
    headPivot.add(jawPivot);

    const lowerJaw = makeMesh(raptorGeos.lowerJaw, bellyMat);
    lowerJaw.position.set(0, -0.04, 0.26);
    jawPivot.add(lowerJaw);

    for (let i = 0; i < 2; i++) {
      [-1, 1].forEach((side) => {
        const tooth = makeMesh(raptorGeos.lowerTooth, sharedTeethMat, false, false);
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

      const upperArm = makeMesh(raptorGeos.upperArm, bodyMat);
      upperArm.position.set(0, -0.1, 0.06);
      upperArm.rotation.x = 0.55;
      armPivot.add(upperArm);

      const foreArm = makeMesh(raptorGeos.foreArm, bellyMat);
      foreArm.position.set(0, -0.22, 0.2);
      foreArm.rotation.x = -0.65;
      armPivot.add(foreArm);

      const claw = makeMesh(raptorGeos.armClaw, sharedClawMat);
      claw.position.set(0, -0.31, 0.29);
      claw.rotation.x = 1.9;
      armPivot.add(claw);

      arms.push(armPivot);
    });

    // Long Articulated Balancing Tail (3 segments)
    const tailBase = new THREE.Group();
    tailBase.position.set(0, 0.06, -0.5);
    torsoPivot.add(tailBase);

    const t1 = makeMesh(raptorGeos.tail1, bodyMat);
    t1.position.set(0, 0.0, -0.32);
    tailBase.add(t1);

    const tailMid = new THREE.Group();
    tailMid.position.set(0, 0.02, -0.66);
    tailBase.add(tailMid);

    const t2 = makeMesh(raptorGeos.tail2, bodyMat);
    t2.position.set(0, 0, -0.36);
    tailMid.add(t2);

    const t2Stripe = makeMesh(raptorGeos.tail2Stripe, stripeMat);
    t2Stripe.position.set(0, 0.08, -0.36);
    tailMid.add(t2Stripe);

    const tailTip = new THREE.Group();
    tailTip.position.set(0, 0.01, -0.74);
    tailMid.add(tailTip);

    const t3 = makeMesh(raptorGeos.tailTip, ridgeMat);
    t3.rotation.x = -Math.PI / 2;
    t3.position.set(0, 0, -0.42);
    tailTip.add(t3);

    // Articulated Bipedal Stride Legs (thigh -> knee -> shin -> sickle claw foot)
    const legs = [];
    [-1, 1].forEach((side) => {
      const hipPivot = new THREE.Group();
      hipPivot.position.set(side * 0.34, 1.02, -0.06);
      rig.add(hipPivot);

      const thigh = makeMesh(raptorGeos.thigh, bodyMat);
      thigh.position.set(0, -0.22, 0.04);
      thigh.rotation.x = -0.22;
      hipPivot.add(thigh);

      const kneePivot = new THREE.Group();
      kneePivot.position.set(0, -0.46, 0.12);
      hipPivot.add(kneePivot);

      const shin = makeMesh(raptorGeos.shin, bellyMat);
      shin.position.set(0, -0.24, -0.08);
      shin.rotation.x = 0.35;
      kneePivot.add(shin);

      const foot = makeMesh(raptorGeos.foot, bodyMat);
      foot.position.set(0, -0.5, 0.02);
      kneePivot.add(foot);

      const sickle = makeMesh(raptorGeos.sickle, sharedClawMat);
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

  // 3 Raptors circling the Sunken Doric Temple at (-42, 6), strictly within x:-26..-50, z:-14..14
  const raptorConfigs = [
    { cx: -42.0, cz: 6.0, rx: 6.2, rz: 5.5, speed: 0.48, phase: 0.0, wobble: 0.35, scale: 1.08, palette: raptorPalettes[0] },
    { cx: -42.0, cz: 6.0, rx: 7.0, rz: 6.1, speed: 0.44, phase: 2.1, wobble: 0.35, scale: 1.0, palette: raptorPalettes[1] },
    { cx: -42.0, cz: 6.0, rx: 5.4, rz: 5.0, speed: 0.47, phase: 4.2, wobble: 0.3, scale: 0.94, palette: raptorPalettes[2] }
  ];

  const raptors = raptorConfigs.map((cfg) => {
    const model = createRaptor(cfg.palette, cfg.scale);
    group.add(model.root);
    return { cfg, model };
  });

  // ---------------------------------------------------------------------------
  // 1B. TOWERING ARTICULATED T-REX DINOSAUR (Apex predator patrolling West Forest)
  // ---------------------------------------------------------------------------
  const trexMatHide = flatMat(0x523c26, { roughness: 0.8 });
  const trexMatBack = flatMat(0x3a291a, { roughness: 0.84 });
  const trexMatBelly = flatMat(0xcfb17b, { roughness: 0.86 });
  const trexMatStripe = flatMat(0x23180f, { roughness: 0.85 });
  const trexMatRidge = flatMat(0xc48b35, { roughness: 0.72 });
  const trexMatMaw = flatMat(0x6b1d20, { roughness: 0.75 });
  const trexMatEye = flatMat(0xff8c1a, {
    roughness: 0.2,
    emissive: 0xff6a00,
    emissiveIntensity: 1.8
  });

  // Shared geometries for repeated T-Rex armor plates, fangs, limbs, toes & claws
  const trexGeos = {
    pelvis: new THREE.BoxGeometry(1.36, 1.18, 1.5),
    ribcage: new THREE.BoxGeometry(1.48, 1.38, 1.95),
    chest: new THREE.BoxGeometry(1.26, 1.12, 0.92),
    belly: new THREE.BoxGeometry(1.1, 0.36, 2.35),
    stripe: new THREE.BoxGeometry(1.52, 0.26, 0.28),
    osteoderm: new THREE.ConeGeometry(0.13, 0.38, 4),
    neck: new THREE.BoxGeometry(0.88, 0.92, 1.18),
    throat: new THREE.BoxGeometry(0.68, 0.32, 0.98),
    skull: new THREE.BoxGeometry(1.06, 0.94, 1.08),
    brow: new THREE.BoxGeometry(0.24, 0.2, 0.56),
    snout: new THREE.BoxGeometry(0.76, 0.62, 1.14),
    nostril: new THREE.BoxGeometry(0.14, 0.14, 0.18),
    eye: new THREE.BoxGeometry(0.14, 0.15, 0.18),
    upperTooth: new THREE.ConeGeometry(0.055, 0.22, 4),
    lowerJaw: new THREE.BoxGeometry(0.68, 0.32, 1.24),
    innerMouth: new THREE.BoxGeometry(0.56, 0.12, 0.95),
    lowerTooth: new THREE.ConeGeometry(0.048, 0.19, 4),
    upperArm: new THREE.BoxGeometry(0.2, 0.44, 0.22),
    foreArm: new THREE.BoxGeometry(0.16, 0.36, 0.16),
    handClaw: new THREE.ConeGeometry(0.045, 0.18, 3),
    tail1: new THREE.BoxGeometry(0.96, 0.92, 1.48),
    tail2: new THREE.BoxGeometry(0.7, 0.68, 1.56),
    tail3: new THREE.BoxGeometry(0.44, 0.42, 1.52),
    tailTip: new THREE.ConeGeometry(0.24, 1.45, 4),
    tailStripe: new THREE.BoxGeometry(0.74, 0.2, 0.34),
    thigh: new THREE.BoxGeometry(0.64, 1.32, 0.96),
    kneeCap: new THREE.BoxGeometry(0.5, 0.42, 0.58),
    shin: new THREE.BoxGeometry(0.4, 1.18, 0.46),
    ankle: new THREE.BoxGeometry(0.34, 0.44, 0.4),
    footPad: new THREE.BoxGeometry(0.58, 0.2, 0.68),
    toe: new THREE.BoxGeometry(0.17, 0.16, 0.52),
    talon: new THREE.ConeGeometry(0.075, 0.3, 4)
  };

  function createTRex(scale = 1.0) {
    const root = new THREE.Group();
    root.name = 'forest-trex';
    const rig = new THREE.Group();
    root.add(rig);

    // Massive pelvis / torso pivot at hip height (~2.38 units above ground)
    const pelvisPivot = new THREE.Group();
    pelvisPivot.position.set(0, 2.38, 0);
    rig.add(pelvisPivot);

    const pelvis = makeMesh(trexGeos.pelvis, trexMatHide);
    pelvis.position.set(0, 0.08, -0.35);
    pelvis.rotation.x = 0.08;
    pelvisPivot.add(pelvis);

    const ribcage = makeMesh(trexGeos.ribcage, trexMatHide);
    ribcage.position.set(0, 0.28, 0.85);
    ribcage.rotation.x = 0.14;
    pelvisPivot.add(ribcage);

    const chest = makeMesh(trexGeos.chest, trexMatBack);
    chest.position.set(0, 0.42, 1.72);
    chest.rotation.x = 0.26;
    pelvisPivot.add(chest);

    const belly = makeMesh(trexGeos.belly, trexMatBelly);
    belly.position.set(0, -0.36, 0.68);
    belly.rotation.x = 0.14;
    pelvisPivot.add(belly);

    // Dark primal tiger-stripes & osteoderm ridge plates along spine
    for (let i = 0; i < 5; i++) {
      const zOff = 1.48 - i * 0.58;
      const yOff = 0.78 - i * 0.08;
      const stripe = makeMesh(trexGeos.stripe, trexMatStripe);
      stripe.position.set(0, yOff, zOff);
      stripe.rotation.x = 0.14;
      pelvisPivot.add(stripe);

      const ridge = makeMesh(trexGeos.osteoderm, trexMatRidge);
      ridge.position.set(0, yOff + 0.34, zOff);
      ridge.rotation.x = -0.32;
      pelvisPivot.add(ridge);
    }

    // Thick S-Curved Muscular Neck + Massive Tyrannosaur Skull
    const neckPivot = new THREE.Group();
    neckPivot.position.set(0, 0.58, 1.98);
    pelvisPivot.add(neckPivot);

    const neck = makeMesh(trexGeos.neck, trexMatHide);
    neck.position.set(0, 0.36, 0.42);
    neck.rotation.x = -0.46;
    neckPivot.add(neck);

    const throat = makeMesh(trexGeos.throat, trexMatBelly);
    throat.position.set(0, 0.02, 0.52);
    throat.rotation.x = -0.46;
    neckPivot.add(throat);

    const headPivot = new THREE.Group();
    headPivot.position.set(0, 0.72, 0.86);
    neckPivot.add(headPivot);

    const skull = makeMesh(trexGeos.skull, trexMatHide);
    skull.position.set(0, 0.16, 0.32);
    headPivot.add(skull);

    const snout = makeMesh(trexGeos.snout, trexMatBack);
    snout.position.set(0, 0.08, 1.24);
    headPivot.add(snout);

    // Prominent bony brow crests, nostrils & blazing amber predator eyes
    [-1, 1].forEach((side) => {
      const brow = makeMesh(trexGeos.brow, trexMatRidge);
      brow.position.set(side * 0.46, 0.62, 0.54);
      brow.rotation.z = -side * 0.18;
      headPivot.add(brow);

      const eye = makeMesh(trexGeos.eye, trexMatEye, false, false);
      eye.position.set(side * 0.5, 0.38, 0.6);
      headPivot.add(eye);

      const nostril = makeMesh(trexGeos.nostril, trexMatStripe, false, false);
      nostril.position.set(side * 0.24, 0.28, 1.66);
      headPivot.add(nostril);
    });

    // Upper serrated fangs (5 pairs)
    for (let i = 0; i < 5; i++) {
      [-1, 1].forEach((side) => {
        const tooth = makeMesh(trexGeos.upperTooth, sharedTeethMat, false, false);
        tooth.position.set(side * 0.3, -0.26, 0.84 + i * 0.22);
        tooth.rotation.x = Math.PI;
        headPivot.add(tooth);
      });
    }

    // Hinged Deep Lower Jaw (wide roaring snaps!)
    const jawPivot = new THREE.Group();
    jawPivot.position.set(0, -0.18, 0.38);
    headPivot.add(jawPivot);

    const lowerJaw = makeMesh(trexGeos.lowerJaw, trexMatBelly);
    lowerJaw.position.set(0, -0.16, 0.72);
    jawPivot.add(lowerJaw);

    const innerMouth = makeMesh(trexGeos.innerMouth, trexMatMaw, false, false);
    innerMouth.position.set(0, -0.02, 0.66);
    jawPivot.add(innerMouth);

    for (let i = 0; i < 4; i++) {
      [-1, 1].forEach((side) => {
        const tooth = makeMesh(trexGeos.lowerTooth, sharedTeethMat, false, false);
        tooth.position.set(side * 0.25, 0.06, 0.48 + i * 0.22);
        jawPivot.add(tooth);
      });
    }

    // Iconic Tiny Two-Fingered T-Rex Forearms
    const arms = [];
    [-1, 1].forEach((side) => {
      const armPivot = new THREE.Group();
      armPivot.position.set(side * 0.68, -0.12, 1.62);
      pelvisPivot.add(armPivot);

      const upperArm = makeMesh(trexGeos.upperArm, trexMatHide);
      upperArm.position.set(0, -0.18, 0.06);
      upperArm.rotation.x = 0.42;
      armPivot.add(upperArm);

      const foreArm = makeMesh(trexGeos.foreArm, trexMatBelly);
      foreArm.position.set(0, -0.36, 0.26);
      foreArm.rotation.x = -0.78;
      armPivot.add(foreArm);

      [-0.045, 0.045].forEach((offset) => {
        const claw = makeMesh(trexGeos.handClaw, sharedClawMat);
        claw.position.set(offset, -0.46, 0.42);
        claw.rotation.x = 1.75;
        armPivot.add(claw);
      });

      arms.push(armPivot);
    });

    // Heavy 4-Segment Counter-Balancing Tail
    const tailBase = new THREE.Group();
    tailBase.position.set(0, 0.08, -1.04);
    pelvisPivot.add(tailBase);

    const t1 = makeMesh(trexGeos.tail1, trexMatHide);
    t1.position.set(0, 0, -0.68);
    tailBase.add(t1);

    const t1Ridge = makeMesh(trexGeos.osteoderm, trexMatRidge);
    t1Ridge.position.set(0, 0.54, -0.68);
    t1Ridge.rotation.x = -0.4;
    tailBase.add(t1Ridge);

    const tailMid = new THREE.Group();
    tailMid.position.set(0, 0.02, -1.36);
    tailBase.add(tailMid);

    const t2 = makeMesh(trexGeos.tail2, trexMatHide);
    t2.position.set(0, 0, -0.74);
    tailMid.add(t2);

    const t2Stripe = makeMesh(trexGeos.tailStripe, trexMatStripe);
    t2Stripe.position.set(0, 0.28, -0.72);
    tailMid.add(t2Stripe);

    const tailEnd = new THREE.Group();
    tailEnd.position.set(0, 0.02, -1.48);
    tailMid.add(tailEnd);

    const t3 = makeMesh(trexGeos.tail3, trexMatBack);
    t3.position.set(0, 0, -0.72);
    tailEnd.add(t3);

    const tailTip = new THREE.Group();
    tailTip.position.set(0, 0.01, -1.42);
    tailEnd.add(tailTip);

    const t4 = makeMesh(trexGeos.tailTip, trexMatRidge);
    t4.rotation.x = -Math.PI / 2;
    t4.position.set(0, 0, -0.7);
    tailTip.add(t4);

    // Massive Articulated 3-Joint Theropod Legs (hip -> knee -> ankle/3-toed clawed foot)
    const legs = [];
    [-1, 1].forEach((side) => {
      const hipPivot = new THREE.Group();
      hipPivot.position.set(side * 0.78, 2.32, -0.18);
      rig.add(hipPivot);

      const thigh = makeMesh(trexGeos.thigh, trexMatHide);
      thigh.position.set(0, -0.52, 0.08);
      thigh.rotation.x = -0.24;
      hipPivot.add(thigh);

      const kneeCap = makeMesh(trexGeos.kneeCap, trexMatBack);
      kneeCap.position.set(0, -1.04, 0.28);
      hipPivot.add(kneeCap);

      const kneePivot = new THREE.Group();
      kneePivot.position.set(0, -1.08, 0.24);
      hipPivot.add(kneePivot);

      const shin = makeMesh(trexGeos.shin, trexMatBelly);
      shin.position.set(0, -0.52, -0.18);
      shin.rotation.x = 0.36;
      kneePivot.add(shin);

      const anklePivot = new THREE.Group();
      anklePivot.position.set(0, -1.04, -0.34);
      kneePivot.add(anklePivot);

      const ankle = makeMesh(trexGeos.ankle, trexMatHide);
      ankle.position.set(0, -0.12, 0.16);
      ankle.rotation.x = -0.55;
      anklePivot.add(ankle);

      const footPad = makeMesh(trexGeos.footPad, trexMatBack);
      footPad.position.set(0, -0.22, 0.32);
      anklePivot.add(footPad);

      // 3 Spreading clawed stomping toes
      [-0.22, 0, 0.22].forEach((tx, tIdx) => {
        const toe = makeMesh(trexGeos.toe, trexMatHide);
        toe.position.set(tx, -0.24, 0.66 + (tIdx === 1 ? 0.08 : 0));
        toe.rotation.y = tx * 0.8;
        anklePivot.add(toe);

        const talon = makeMesh(trexGeos.talon, sharedClawMat);
        talon.position.set(tx * 1.15, -0.24, 0.98 + (tIdx === 1 ? 0.08 : 0));
        talon.rotation.set(1.48, tx * 0.8, 0);
        anklePivot.add(talon);
      });

      legs.push({ hipPivot, kneePivot, anklePivot, side });
    });

    rig.scale.setScalar(scale);

    return {
      root,
      rig,
      pelvisPivot,
      neckPivot,
      headPivot,
      jawPivot,
      arms,
      tailBase,
      tailMid,
      tailEnd,
      tailTip,
      legs
    };
  }

  // Towering T-Rex patrolling the heart of the West Forest clearing (between Bridge, Temple & Lookout)
  const trexCfg = {
    cx: -35.2,
    cz: -0.4,
    rx: 4.3,
    rz: 3.9,
    speed: 0.21,
    phase: 1.15,
    wobble: 0.28,
    scale: 1.04
  };
  const trex = { cfg: trexCfg, model: createTRex(trexCfg.scale) };
  group.add(trex.model.root);

  // ---------------------------------------------------------------------------
  // 2. PROCEDURAL LOW-POLY SABRETOOTHS (2 big cats stalking near Lookout Tower)
  // ---------------------------------------------------------------------------
  const sabrePalettes = [
    { fur: 0xc98a3e, belly: 0xead4a8, stripe: 0x4a2e16, mane: 0xa66b28, nose: 0x2b1d15, eye: 0x86efac },
    { fur: 0xb87832, belly: 0xe3c998, stripe: 0x3b2210, mane: 0x8f571e, nose: 0x241710, eye: 0xfde047 }
  ];

  // Shared BufferGeometry set reused across all Sabretooths
  const sabreGeos = {
    shoulders: new THREE.BoxGeometry(0.76, 0.64, 0.72),
    torso: new THREE.BoxGeometry(0.62, 0.52, 0.88),
    rump: new THREE.BoxGeometry(0.56, 0.48, 0.44),
    belly: new THREE.BoxGeometry(0.52, 0.16, 1.32),
    stripe: new THREE.BoxGeometry(0.66, 0.26, 0.12),
    cranium: new THREE.BoxGeometry(0.56, 0.46, 0.52),
    ruff: new THREE.BoxGeometry(0.64, 0.34, 0.24),
    muzzle: new THREE.BoxGeometry(0.36, 0.26, 0.32),
    nose: new THREE.BoxGeometry(0.16, 0.1, 0.08),
    ear: new THREE.ConeGeometry(0.1, 0.2, 4),
    eye: new THREE.BoxGeometry(0.08, 0.07, 0.06),
    lowerJaw: new THREE.BoxGeometry(0.28, 0.12, 0.32),
    fang: new THREE.ConeGeometry(0.052, 0.42, 5),
    tail1: new THREE.BoxGeometry(0.16, 0.16, 0.44),
    tailTip: new THREE.BoxGeometry(0.14, 0.14, 0.22),
    upperFront: new THREE.BoxGeometry(0.24, 0.44, 0.26),
    upperBack: new THREE.BoxGeometry(0.22, 0.44, 0.28),
    lowerLeg: new THREE.BoxGeometry(0.18, 0.36, 0.18),
    paw: new THREE.BoxGeometry(0.22, 0.1, 0.28)
  };

  function createSabretooth(palette, scale = 1.0) {
    const root = new THREE.Group();
    const rig = new THREE.Group();
    root.add(rig);

    const furMat = flatMat(palette.fur, { roughness: 0.84 });
    const bellyMat = flatMat(palette.belly, { roughness: 0.88 });
    const stripeMat = flatMat(palette.stripe, { roughness: 0.85 });
    const maneMat = flatMat(palette.mane, { roughness: 0.86 });
    const noseMat = flatMat(palette.nose, { roughness: 0.6 });
    const eyeMat = flatMat(palette.eye, {
      roughness: 0.2,
      emissive: palette.eye,
      emissiveIntensity: 0.85
    });

    // Body pivot at stalking shoulder height (~0.84 units above ground)
    const bodyPivot = new THREE.Group();
    bodyPivot.position.set(0, 0.84, 0);
    rig.add(bodyPivot);

    const shoulders = makeMesh(sabreGeos.shoulders, maneMat);
    shoulders.position.set(0, 0.06, 0.44);
    bodyPivot.add(shoulders);

    const torso = makeMesh(sabreGeos.torso, furMat);
    torso.position.set(0, 0.0, -0.2);
    bodyPivot.add(torso);

    const rump = makeMesh(sabreGeos.rump, furMat);
    rump.position.set(0, -0.02, -0.68);
    bodyPivot.add(rump);

    const belly = makeMesh(sabreGeos.belly, bellyMat);
    belly.position.set(0, -0.24, 0.08);
    bodyPivot.add(belly);

    for (let i = 0; i < 4; i++) {
      const stripe = makeMesh(sabreGeos.stripe, stripeMat);
      stripe.position.set(0, 0.14, 0.42 - i * 0.32);
      bodyPivot.add(stripe);
    }

    const headPivot = new THREE.Group();
    headPivot.position.set(0, 0.12, 0.86);
    bodyPivot.add(headPivot);

    const cranium = makeMesh(sabreGeos.cranium, furMat);
    cranium.position.set(0, 0.04, 0.18);
    headPivot.add(cranium);

    const ruff = makeMesh(sabreGeos.ruff, maneMat);
    ruff.position.set(0, 0.0, 0.04);
    headPivot.add(ruff);

    const muzzle = makeMesh(sabreGeos.muzzle, bellyMat);
    muzzle.position.set(0, -0.04, 0.52);
    headPivot.add(muzzle);

    const nose = makeMesh(sabreGeos.nose, noseMat);
    nose.position.set(0, 0.03, 0.68);
    headPivot.add(nose);

    [-1, 1].forEach((side) => {
      const ear = makeMesh(sabreGeos.ear, furMat);
      ear.position.set(side * 0.21, 0.32, 0.12);
      ear.rotation.z = -side * 0.2;
      headPivot.add(ear);

      const eye = makeMesh(sabreGeos.eye, eyeMat, false, false);
      eye.position.set(side * 0.19, 0.1, 0.44);
      headPivot.add(eye);
    });

    const jawPivot = new THREE.Group();
    jawPivot.position.set(0, -0.14, 0.32);
    headPivot.add(jawPivot);

    const lowerJaw = makeMesh(sabreGeos.lowerJaw, bellyMat);
    lowerJaw.position.set(0, -0.02, 0.16);
    jawPivot.add(lowerJaw);

    // Prominent ivory-white sabre fangs
    [-1, 1].forEach((side) => {
      const fangUpper = makeMesh(sabreGeos.fang, sharedFangMat);
      fangUpper.position.set(side * 0.125, -0.26, 0.58);
      fangUpper.rotation.x = Math.PI + 0.12;
      headPivot.add(fangUpper);
    });

    const tailPivot = new THREE.Group();
    tailPivot.position.set(0, 0.06, -0.88);
    bodyPivot.add(tailPivot);

    const tailSeg1 = makeMesh(sabreGeos.tail1, furMat);
    tailSeg1.position.set(0, -0.06, -0.2);
    tailSeg1.rotation.x = -0.35;
    tailPivot.add(tailSeg1);

    const tailTip = makeMesh(sabreGeos.tailTip, stripeMat);
    tailTip.position.set(0, -0.16, -0.46);
    tailTip.rotation.x = -0.15;
    tailPivot.add(tailTip);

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
        spec.isFront ? sabreGeos.upperFront : sabreGeos.upperBack,
        furMat
      );
      upperMesh.position.set(0, -0.18, 0);
      upperPivot.add(upperMesh);

      const lowerPivot = new THREE.Group();
      lowerPivot.position.set(0, -0.38, 0);
      upperPivot.add(lowerPivot);

      const lowerMesh = makeMesh(sabreGeos.lowerLeg, furMat);
      lowerMesh.position.set(0, -0.16, 0.02);
      lowerPivot.add(lowerMesh);

      const paw = makeMesh(sabreGeos.paw, bellyMat);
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

  // Shared prop geometries across all boulder clusters & mushrooms
  const rockGeos = [
    new THREE.DodecahedronGeometry(1.0, 0),
    new THREE.IcosahedronGeometry(1.0, 0)
  ];
  const mossCapGeo = new THREE.DodecahedronGeometry(0.92, 0);
  const shroomStemGeo = new THREE.CylinderGeometry(0.04, 0.06, 0.24, 5);
  const shroomCapGeo = new THREE.ConeGeometry(0.18, 0.15, 6);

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
    { x: -35.2, z: -0.4, scale: 1.05 }, // Central mossy outcrop circled by the T-Rex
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

      const mossCap = makeMesh(
        mossCapGeo,
        (idx + i) % 2 === 0 ? mossMatBright : mossMatDeep,
        false,
        true
      );
      mossCap.scale.set(sx * 0.88, sy * 0.36, sz * 0.88);
      mossCap.rotation.y = rand() * Math.PI;
      mossCap.position.set(rx, ry + sy * 0.72, rz);
      cluster.add(mossCap);
    }

    const shroomCount = 1 + (idx % 2);
    for (let m = 0; m < shroomCount; m++) {
      const ma = rand() * Math.PI * 2;
      const md = 0.95 + rand() * 0.9;
      const mx = cl.x + Math.cos(ma) * md;
      const mz = cl.z + Math.sin(ma) * md;
      const my = sampleY(mx, mz);

      const shroom = new THREE.Group();
      shroom.position.set(mx, my, mz);

      const stem = makeMesh(shroomStemGeo, stemMat, false, false);
      stem.position.y = 0.12;
      shroom.add(stem);

      const cap = makeMesh(shroomCapGeo, shroomGlowMat, false, false);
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
    const baseCol = paletteF[i % paletteF.length];

    fireflyBase.push({
      x: fx,
      z: fz,
      groundY,
      baseHeight,
      phase: rand() * Math.PI * 2,
      speed: 0.55 + rand() * 0.95,
      driftX: 0.35 + rand() * 0.85,
      driftZ: 0.35 + rand() * 0.85,
      r: baseCol.r,
      g: baseCol.g,
      b: baseCol.b
    });

    fireflyPositions[i * 3] = fx;
    fireflyPositions[i * 3 + 1] = groundY + baseHeight;
    fireflyPositions[i * 3 + 2] = fz;

    fireflyColors[i * 3] = baseCol.r;
    fireflyColors[i * 3 + 1] = baseCol.g;
    fireflyColors[i * 3 + 2] = baseCol.b;
  }

  const fireflyGeo = new THREE.BufferGeometry();
  fireflyGeo.setAttribute('position', new THREE.BufferAttribute(fireflyPositions, 3));
  fireflyGeo.setAttribute('color', new THREE.BufferAttribute(fireflyColors, 3));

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

  const fireflyMatOpts = {
    size: fireflyMap ? 0.95 : 0.42,
    vertexColors: true,
    transparent: true,
    opacity: 0.92,
    blending: THREE.AdditiveBlending,
    depthWrite: false
  };
  if (fireflyMap) fireflyMatOpts.map = fireflyMap;

  const fireflyMat = new THREE.PointsMaterial(fireflyMatOpts);

  const fireflies = new THREE.Points(fireflyGeo, fireflyMat);
  fireflies.name = 'forest-emerald-fireflies';
  group.add(fireflies);

  scene.add(group);

  // ---------------------------------------------------------------------------
  // 5. PATROL CURVE + ZERO-ALLOCATION ANIMATION UPDATE(t)
  // ---------------------------------------------------------------------------
  // Hoisted reusable scratch objects — zero per-frame allocations inside update(t)
  const _patrolCurr = { x: 0, z: 0, dx: 0, dz: 0 };
  const _patrolPrev = { x: 0, z: 0, dx: 0, dz: 0 };
  const _patrolNext = { x: 0, z: 0, dx: 0, dz: 0 };

  function wrapAngle(a) {
    let r = (a + Math.PI) % (Math.PI * 2);
    if (r < 0) r += Math.PI * 2;
    return r - Math.PI;
  }

  function evalPatrol(cfg, angle, out) {
    const dirSign = cfg.speed >= 0 ? 1 : -1;
    out.x = cfg.cx + Math.cos(angle) * cfg.rx + Math.sin(angle * 2) * cfg.wobble;
    out.z = cfg.cz + Math.sin(angle) * cfg.rz + Math.cos(angle * 2) * (cfg.wobble * 0.7);
    out.dx = (-Math.sin(angle) * cfg.rx + Math.cos(angle * 2) * cfg.wobble * 2) * dirSign;
    out.dz = (Math.cos(angle) * cfg.rz - Math.sin(angle * 2) * (cfg.wobble * 0.7) * 2) * dirSign;
    return out;
  }

  function evalPatrolTurnRate(cfg, angle) {
    const dirSign = cfg.speed >= 0 ? 1 : -1;
    const eps = 0.08 * dirSign;
    evalPatrol(cfg, angle - eps, _patrolPrev);
    evalPatrol(cfg, angle + eps, _patrolNext);
    const hPrev = Math.atan2(_patrolPrev.dx, _patrolPrev.dz);
    const hNext = Math.atan2(_patrolNext.dx, _patrolNext.dz);
    return wrapAngle(hNext - hPrev) / 0.16;
  }

  function update(t) {
    const time = typeof t === 'number' ? t : 0;

    // --- Animate 3 Raptors circling the Doric Temple ---
    for (let i = 0; i < raptors.length; i++) {
      const { cfg, model } = raptors[i];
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
      evalPatrol(cfg, angle, _patrolCurr);
      const groundY = sampleY(_patrolCurr.x, _patrolCurr.z);

      const turnRate = evalPatrolTurnRate(cfg, angle);
      const bank = -Math.tanh(turnRate * 0.55) * 0.24;
      const turnLook = Math.tanh(turnRate * 0.5) * 0.22;

      const stride = warpedTime * 6.8 + cfg.phase * 1.7;
      const strideAmp = 0.88 + (speedMod - 1) * 0.45;
      const bob = Math.abs(Math.sin(stride)) * 0.14 * strideAmp;

      model.root.position.set(_patrolCurr.x, groundY + bob * 0.35, _patrolCurr.z);
      model.root.rotation.y = Math.atan2(_patrolCurr.dx, _patrolCurr.dz);

      const stepLen = Math.hypot(_patrolCurr.dx, _patrolCurr.dz) || 1;
      const fwdY = sampleY(
        _patrolCurr.x + (_patrolCurr.dx / stepLen) * 0.7,
        _patrolCurr.z + (_patrolCurr.dz / stepLen) * 0.7
      );
      const slopePitch = Math.atan2(groundY - fwdY, 0.7) * 0.55;
      model.rig.rotation.x = slopePitch + (speedMod - 1) * 0.12;
      model.rig.rotation.z = bank;

      model.torsoPivot.position.y = 1.08 + Math.sin(stride * 2) * 0.05 * strideAmp;
      model.torsoPivot.rotation.x = 0.06 + Math.sin(stride * 2) * 0.045 + (speedMod - 1) * 0.1;
      model.torsoPivot.rotation.y = Math.sin(stride) * 0.055;
      model.torsoPivot.rotation.z = Math.sin(stride) * 0.065;

      model.neckPivot.rotation.x = Math.sin(stride * 2 - 0.6) * 0.08 - (speedMod - 1) * 0.06;
      model.neckPivot.rotation.y = turnLook * 0.45 + Math.sin(time * 1.2 + cfg.phase) * 0.07;
      model.headPivot.rotation.y = turnLook * 0.55 + Math.sin(time * 1.85 + cfg.phase) * 0.18;
      model.headPivot.rotation.x = -0.03 + Math.sin(stride * 2 - 1.1) * 0.05 + Math.sin(time * 1.1 + i) * 0.04;
      model.headPivot.rotation.z = -bank * 0.35 + Math.sin(time * 1.4 + cfg.phase) * 0.05;

      const snapWave = Math.max(0, Math.sin(time * 3.1 + i * 2.1));
      model.jawPivot.rotation.x = Math.pow(snapWave, 3) * 0.48 + 0.04;

      model.arms[0].rotation.x = Math.sin(stride) * 0.22 * strideAmp;
      model.arms[1].rotation.x = -Math.sin(stride) * 0.22 * strideAmp;

      for (let l = 0; l < model.legs.length; l++) {
        const leg = model.legs[l];
        const phaseOffset = l === 0 ? 0 : Math.PI;
        const s = Math.sin(stride + phaseOffset);
        const c = Math.cos(stride + phaseOffset);
        leg.hipPivot.rotation.x = s * 0.68 * strideAmp;
        leg.kneePivot.rotation.x = Math.max(0, -c) * 0.75 * strideAmp - 0.12;
      }

      const tailCurveBias = Math.tanh(turnRate * 0.45) * 0.18;
      model.tailBase.rotation.y = tailCurveBias + Math.sin(stride - 0.4) * 0.24;
      model.tailBase.rotation.x = Math.sin(stride * 2) * 0.06 - (speedMod - 1) * 0.08;
      model.tailMid.rotation.y = tailCurveBias * 0.8 + Math.sin(stride - 1.1) * 0.28;
      model.tailTip.rotation.y = tailCurveBias * 0.6 + Math.sin(stride - 1.8) * 0.34;
    }

    // --- Animate Towering Patrolling T-Rex Dinosaur ---
    {
      const cfg = trex.cfg;
      const model = trex.model;

      // Deliberate heavy apex cadence with territorial slowdowns & thunderous surges
      const tw1 = 0.42;
      const tw2 = 0.96;
      const tp1 = cfg.phase * 1.1;
      const tp2 = cfg.phase * 1.7 + 0.4;
      const ta1 = 0.18;
      const ta2 = 0.07;
      const speedMod = 1 + ta1 * Math.cos(tw1 * time + tp1) + ta2 * Math.cos(tw2 * time + tp2);
      const warpedTime =
        time +
        (ta1 / tw1) * Math.sin(tw1 * time + tp1) +
        (ta2 / tw2) * Math.sin(tw2 * time + tp2);

      const angle = warpedTime * cfg.speed + cfg.phase;
      evalPatrol(cfg, angle, _patrolCurr);
      const groundY = sampleY(_patrolCurr.x, _patrolCurr.z);

      // Smooth heavy banking & turn look-ahead
      const turnRate = evalPatrolTurnRate(cfg, angle);
      const bank = -Math.tanh(turnRate * 0.42) * 0.16;
      const turnLook = Math.tanh(turnRate * 0.48) * 0.26;

      // Heavy thunderous bipedal stride cycle
      const stride = warpedTime * 3.15 + cfg.phase;
      const strideAmp = 0.9 + (speedMod - 1) * 0.38;
      const sSin = Math.sin(stride);
      const stompLift = Math.pow(Math.abs(sSin), 0.65);
      // Sharp downward recoil right as each foot slams down
      const impactDip = Math.pow(Math.max(0, Math.cos(stride * 2)), 2) * 0.11 * strideAmp;

      model.root.position.set(_patrolCurr.x, groundY, _patrolCurr.z);
      model.root.rotation.y = Math.atan2(_patrolCurr.dx, _patrolCurr.dz);

      // Terrain slope alignment (sampled across longer theropod stance)
      const stepLen = Math.hypot(_patrolCurr.dx, _patrolCurr.dz) || 1;
      const fx = _patrolCurr.dx / stepLen;
      const fz = _patrolCurr.dz / stepLen;
      const hFront = sampleY(_patrolCurr.x + fx * 1.4, _patrolCurr.z + fz * 1.4);
      const hBack = sampleY(_patrolCurr.x - fx * 1.4, _patrolCurr.z - fz * 1.4);
      const slopePitch = Math.max(-0.24, Math.min(0.24, -Math.atan2(hFront - hBack, 2.8) * 0.52));
      model.rig.rotation.x = slopePitch;
      model.rig.rotation.z = bank;

      // Thunderous pelvis bob, lateral weight transfer & counter-balance pitch
      model.pelvisPivot.position.y = 2.38 + stompLift * 0.24 * strideAmp - impactDip;
      model.pelvisPivot.position.x = sSin * 0.11 * strideAmp;
      model.pelvisPivot.rotation.x = 0.05 + Math.sin(stride * 2 - 0.5) * 0.055 + (speedMod - 1) * 0.08;
      model.pelvisPivot.rotation.y = -sSin * 0.07 + turnLook * 0.15;
      model.pelvisPivot.rotation.z = sSin * 0.085;

      // Periodic intimidating apex roar + snapping jaw cycle
      const roarCycle = ((time * 0.23) % 1 + 1) % 1;
      let roarOpen = 0;
      let roarHeadLift = 0;
      if (roarCycle > 0.68) {
        const rp = (roarCycle - 0.68) / 0.32;
        const env = Math.sin(rp * Math.PI);
        roarOpen = Math.pow(env, 0.7) * 0.54;
        roarHeadLift = env * 0.2;
      }
      const snapPulse = Math.pow(Math.max(0, Math.sin(time * 2.15 + 0.6)), 5) * 0.36;
      const jawAngle = Math.min(0.62, Math.max(roarOpen, snapPulse) + 0.04);

      // Stabilized muscular neck & scanning cranium with jaw snap recoil
      model.neckPivot.rotation.x = -roarHeadLift * 0.45 + Math.sin(stride * 2 - 0.9) * 0.065;
      model.neckPivot.rotation.y = turnLook * 0.48 + Math.sin(time * 0.85) * 0.09;
      model.headPivot.rotation.x = -roarHeadLift * 0.55 - 0.04 + Math.sin(stride * 2 - 1.35) * 0.045;
      model.headPivot.rotation.y = turnLook * 0.52 + Math.sin(time * 1.15 + 0.8) * 0.15;
      model.headPivot.rotation.z = -bank * 0.4 - sSin * 0.045;
      model.jawPivot.rotation.x = jawAngle;

      // Glowing eye flare during roar
      trexMatEye.emissiveIntensity = 1.65 + roarOpen * 1.9;

      // Tiny forearm counter-bob
      model.arms[0].rotation.x = 0.08 + Math.sin(stride - 0.3) * 0.18 * strideAmp;
      model.arms[1].rotation.x = 0.08 - Math.sin(stride - 0.3) * 0.18 * strideAmp;

      // 3-joint articulated theropod legs (hip -> knee -> ankle)
      for (let l = 0; l < model.legs.length; l++) {
        const leg = model.legs[l];
        const phaseOffset = l === 0 ? 0 : Math.PI;
        const ls = Math.sin(stride + phaseOffset);
        const lc = Math.cos(stride + phaseOffset);
        const lift = Math.max(0, -lc);
        leg.hipPivot.rotation.x = ls * 0.52 * strideAmp;
        leg.kneePivot.rotation.x = lift * 0.68 * strideAmp - 0.1;
        // Ankle curls up during swing lift and plants flat during stance
        leg.anklePivot.rotation.x = -ls * 0.32 * strideAmp - lift * 0.35;
      }

      // Heavy 4-segment counter-balancing tail whip & turn sweep
      const tailTurn = Math.tanh(turnRate * 0.45) * 0.2;
      model.tailBase.rotation.y = tailTurn - Math.sin(stride - 0.35) * 0.18;
      model.tailBase.rotation.x = -0.02 - Math.sin(stride * 2 - 0.4) * 0.055;
      model.tailMid.rotation.y = tailTurn * 0.9 - Math.sin(stride - 0.95) * 0.24;
      model.tailMid.rotation.x = Math.sin(stride * 2 - 0.9) * 0.04;
      model.tailEnd.rotation.y = tailTurn * 0.75 - Math.sin(stride - 1.55) * 0.3;
      model.tailTip.rotation.y = tailTurn * 0.55 - Math.sin(stride - 2.15) * 0.36;
    }

    // --- Animate 2 Sabretooths stalking near the Lookout Tower ---
    for (let i = 0; i < sabretooths.length; i++) {
      const { cfg, model } = sabretooths[i];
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
      evalPatrol(cfg, angle, _patrolCurr);
      const groundY = sampleY(_patrolCurr.x, _patrolCurr.z);

      const turnRate = evalPatrolTurnRate(cfg, angle);
      const bank = -Math.tanh(turnRate * 0.45) * 0.16;
      const turnLook = Math.tanh(turnRate * 0.45) * 0.2;

      const stride = warpedTime * 4.4 + cfg.phase * 1.3;
      const strideAmp = 0.9 + (speedMod - 1) * 0.4;
      const prowlBob = Math.sin(stride * 2) * 0.045 * strideAmp;

      model.root.position.set(_patrolCurr.x, groundY, _patrolCurr.z);
      model.root.rotation.y = Math.atan2(_patrolCurr.dx, _patrolCurr.dz);

      const stepLen = Math.hypot(_patrolCurr.dx, _patrolCurr.dz) || 1;
      const fwdY = sampleY(
        _patrolCurr.x + (_patrolCurr.dx / stepLen) * 0.8,
        _patrolCurr.z + (_patrolCurr.dz / stepLen) * 0.8
      );
      model.rig.rotation.x = Math.atan2(groundY - fwdY, 0.8) * 0.5;
      model.rig.rotation.z = bank;

      model.bodyPivot.position.y = 0.84 + prowlBob - Math.max(0, 1 - speedMod) * 0.04;
      model.bodyPivot.rotation.x = Math.sin(stride * 2 - 0.5) * 0.035 + (speedMod - 1) * 0.06;
      model.bodyPivot.rotation.z = Math.sin(stride) * 0.06;
      model.bodyPivot.rotation.y = Math.sin(stride) * 0.055 + turnLook * 0.15;

      model.headPivot.rotation.y = turnLook * 0.85 + Math.sin(time * 1.35 + i * 2.4) * 0.16;
      model.headPivot.rotation.x = 0.08 + Math.sin(stride * 2) * 0.04 + Math.sin(time * 0.95 + i * 1.8) * 0.035;
      model.headPivot.rotation.z = -bank * 0.45 + Math.sin(time * 1.1 + i * 2.1) * 0.04;
      const snarl = Math.max(0, Math.sin(time * 1.9 + i * 3.1));
      model.jawPivot.rotation.x = Math.pow(snarl, 4) * 0.28 + 0.03;

      model.tailPivot.rotation.y = Math.tanh(turnRate * 0.4) * 0.16 + Math.sin(stride * 0.85) * 0.32;
      model.tailPivot.rotation.x = Math.sin(stride * 1.7) * 0.08;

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

      const pulse = 0.45 + 0.55 * (0.5 + 0.5 * Math.sin(time * 2.8 + f.phase * 2.1));
      colArr[i * 3] = f.r * pulse;
      colArr[i * 3 + 1] = f.g * pulse;
      colArr[i * 3 + 2] = f.b * pulse;
    }
    fireflyGeo.attributes.position.needsUpdate = true;
    fireflyGeo.attributes.color.needsUpdate = true;
  }

  // Initialize starting pose at t = 0
  update(0);

  return { group, update };
}
