// Map Agent 3: Chicago Loop Downtown Polish
// Zero-import procedural Three.js module enhancing the central Chicago Loop (r < 16.5).
// Exports buildLoopPolish(THREE, scene, terrainHeight) -> { group, update(t) }.

export function buildLoopPolish(THREE, scene, terrainHeight) {
  const group = new THREE.Group();
  group.name = 'ChicagoLoopPolish';

  const getY = typeof terrainHeight === 'function' ? terrainHeight : () => 0.9;

  // ---------------------------------------------------------------------------
  // SHARED MATERIALS (Flat-shaded stylized low-poly palette)
  // ---------------------------------------------------------------------------
  const matConcreteDark = new THREE.MeshStandardMaterial({
    color: '#293548',
    roughness: 0.85,
    metalness: 0.15,
    flatShading: true
  });

  const matArmorSlate = new THREE.MeshStandardMaterial({
    color: '#3f4f66',
    roughness: 0.62,
    metalness: 0.38,
    flatShading: true
  });

  const matSteelTrim = new THREE.MeshStandardMaterial({
    color: '#64748b',
    roughness: 0.45,
    metalness: 0.6,
    flatShading: true
  });

  const matNeonCyan = new THREE.MeshStandardMaterial({
    color: '#bae6fd',
    emissive: '#38bdf8',
    emissiveIntensity: 1.9,
    roughness: 0.25,
    metalness: 0.1,
    flatShading: true
  });

  const matNeonTeal = new THREE.MeshStandardMaterial({
    color: '#a5f3fc',
    emissive: '#22d3ee',
    emissiveIntensity: 1.4,
    roughness: 0.3,
    metalness: 0.1,
    flatShading: true
  });

  const matNeonAmber = new THREE.MeshStandardMaterial({
    color: '#fde68a',
    emissive: '#f59e0b',
    emissiveIntensity: 1.7,
    roughness: 0.3,
    metalness: 0.1,
    flatShading: true
  });

  const matRoadPad = new THREE.MeshStandardMaterial({
    color: '#1b2434',
    roughness: 0.92,
    metalness: 0.08,
    flatShading: true
  });

  const matLampBulb = new THREE.MeshStandardMaterial({
    color: '#e0f2fe',
    emissive: '#7dd3fc',
    emissiveIntensity: 2.1,
    roughness: 0.2,
    flatShading: true
  });

  const matLampPool = new THREE.MeshBasicMaterial({
    color: '#38bdf8',
    transparent: true,
    opacity: 0.16,
    blending: THREE.AdditiveBlending,
    depthWrite: false
  });

  const matSpotlightCone = new THREE.MeshBasicMaterial({
    color: '#7dd3fc',
    transparent: true,
    opacity: 0.13,
    blending: THREE.AdditiveBlending,
    side: THREE.DoubleSide,
    depthWrite: false
  });

  const matSpotlightCore = new THREE.MeshBasicMaterial({
    color: '#e0f2fe',
    transparent: true,
    opacity: 0.2,
    blending: THREE.AdditiveBlending,
    side: THREE.DoubleSide,
    depthWrite: false
  });

  // ---------------------------------------------------------------------------
  // 1. GLOWING NEON STREET GRID & CONCENTRIC PLAZA RINGS (r < 16.5)
  // ---------------------------------------------------------------------------
  const plazaGroup = new THREE.Group();
  plazaGroup.name = 'LoopPlazaAndGrid';
  const centerY = getY(0, 0);

  // Central octagonal dais under Crown Tower
  const daisGeo = new THREE.CylinderGeometry(3.0, 3.35, 0.22, 8);
  const daisMesh = new THREE.Mesh(daisGeo, matConcreteDark);
  daisMesh.position.set(0, centerY + 0.06, 0);
  daisMesh.receiveShadow = true;
  plazaGroup.add(daisMesh);

  // Concentric glowing plaza rings
  const ringSpecs = [
    { radius: 3.15, tube: 0.075, segs: 32, mat: matNeonCyan, yOff: 0.18 },
    { radius: 6.4, tube: 0.06, segs: 48, mat: matNeonTeal, yOff: 0.055 },
    { radius: 11.2, tube: 0.065, segs: 56, mat: matNeonCyan, yOff: 0.055 },
    { radius: 15.85, tube: 0.09, segs: 64, mat: matNeonCyan, yOff: 0.07 }
  ];

  for (let i = 0; i < ringSpecs.length; i++) {
    const spec = ringSpecs[i];
    const rGeo = new THREE.TorusGeometry(spec.radius, spec.tube, 5, spec.segs);
    rGeo.rotateX(Math.PI / 2);
    const rMesh = new THREE.Mesh(rGeo, spec.mat);
    rMesh.position.set(0, centerY + spec.yOff, 0);
    plazaGroup.add(rMesh);
  }

  // Stylized dark-slate promenade curb ring at the moat edge (r = 16.15)
  const curbGeo = new THREE.RingGeometry(15.35, 16.3, 48);
  curbGeo.rotateX(-Math.PI / 2);
  const curbMesh = new THREE.Mesh(curbGeo, matRoadPad);
  curbMesh.position.set(0, centerY + 0.025, 0);
  curbMesh.receiveShadow = true;
  plazaGroup.add(curbMesh);

  // Instanced glowing neon street grid strips + cardinal avenues
  // Build clipped segments inside r <= 15.2 so nothing overhangs the moat.
  const gridStripTransforms = [];
  const avenuePadTransforms = [];
  const dummy = new THREE.Object3D();

  // 4 cardinal avenues (N/S/E/W) connecting Crown Plaza to the 4 bridgeheads
  const cardinalDirs = [
    { angle: 0 },
    { angle: Math.PI / 2 },
    { angle: Math.PI },
    { angle: -Math.PI / 2 }
  ];

  for (let i = 0; i < cardinalDirs.length; i++) {
    const a = cardinalDirs[i].angle;
    const cos = Math.cos(a);
    const sin = Math.sin(a);
    const rStart = 3.2;
    const rEnd = 15.8;
    const len = rEnd - rStart;
    const rMid = (rStart + rEnd) * 0.5;
    const mx = cos * rMid;
    const mz = sin * rMid;
    const my = getY(mx, mz);

    // Asphalt avenue strip
    avenuePadTransforms.push({ x: mx, y: my + 0.03, z: mz, rotY: -a, sx: len, sz: 2.5 });

    // Dual neon curb lines flanking each cardinal avenue
    const sideOffsets = [-1.12, 1.12];
    for (let s = 0; s < sideOffsets.length; s++) {
      const off = sideOffsets[s];
      const ox = mx - sin * off;
      const oz = mz + cos * off;
      gridStripTransforms.push({ x: ox, y: my + 0.055, z: oz, rotY: -a, sx: len, sz: 0.09, cyan: true });
    }

    // Center dashed amber lane guide (3 dashes per avenue)
    for (let d = 0; d < 3; d++) {
      const dr = 5.0 + d * 3.6;
      const dx = cos * dr;
      const dz = sin * dr;
      gridStripTransforms.push({
        x: dx,
        y: getY(dx, dz) + 0.055,
        z: dz,
        rotY: -a,
        sx: 1.5,
        sz: 0.07,
        cyan: false
      });
    }
  }

  // Orthogonal downtown street grid lines at x = ±3.8, ±7.6, ±11.4 and z = ±3.8, ±7.6, ±11.4
  const gridOffsets = [-11.4, -7.6, -3.8, 3.8, 7.6, 11.4];
  const clipRadius = 15.05;
  for (let i = 0; i < gridOffsets.length; i++) {
    const coord = gridOffsets[i];
    const halfSpan = Math.sqrt(Math.max(0, clipRadius * clipRadius - coord * coord));
    if (halfSpan < 1.0) continue;

    // Horizontal (east-west) line at z = coord
    gridStripTransforms.push({
      x: 0,
      y: getY(0, coord) + 0.048,
      z: coord,
      rotY: 0,
      sx: halfSpan * 2,
      sz: 0.065,
      cyan: true
    });

    // Vertical (north-south) line at x = coord
    gridStripTransforms.push({
      x: coord,
      y: getY(coord, 0) + 0.048,
      z: 0,
      rotY: Math.PI / 2,
      sx: halfSpan * 2,
      sz: 0.065,
      cyan: true
    });
  }

  // Create InstancedMesh for cardinal avenue road pads
  const unitStripGeo = new THREE.BoxGeometry(1, 0.03, 1);
  const avenueInst = new THREE.InstancedMesh(unitStripGeo, matRoadPad, avenuePadTransforms.length);
  avenueInst.receiveShadow = true;
  for (let i = 0; i < avenuePadTransforms.length; i++) {
    const t = avenuePadTransforms[i];
    dummy.position.set(t.x, t.y, t.z);
    dummy.rotation.set(0, t.rotY, 0);
    dummy.scale.set(t.sx, 1, t.sz);
    dummy.updateMatrix();
    avenueInst.setMatrixAt(i, dummy.matrix);
  }
  avenueInst.instanceMatrix.needsUpdate = true;
  plazaGroup.add(avenueInst);

  // Split neon strips into cyan & amber instanced meshes (2 draw calls total)
  const cyanStrips = gridStripTransforms.filter((s) => s.cyan);
  const amberStrips = gridStripTransforms.filter((s) => !s.cyan);

  const cyanStripInst = new THREE.InstancedMesh(unitStripGeo, matNeonTeal, cyanStrips.length);
  for (let i = 0; i < cyanStrips.length; i++) {
    const s = cyanStrips[i];
    dummy.position.set(s.x, s.y, s.z);
    dummy.rotation.set(0, s.rotY, 0);
    dummy.scale.set(s.sx, 1.4, s.sz);
    dummy.updateMatrix();
    cyanStripInst.setMatrixAt(i, dummy.matrix);
  }
  cyanStripInst.instanceMatrix.needsUpdate = true;
  plazaGroup.add(cyanStripInst);

  const amberStripInst = new THREE.InstancedMesh(unitStripGeo, matNeonAmber, amberStrips.length);
  for (let i = 0; i < amberStrips.length; i++) {
    const s = amberStrips[i];
    dummy.position.set(s.x, s.y, s.z);
    dummy.rotation.set(0, s.rotY, 0);
    dummy.scale.set(s.sx, 1.4, s.sz);
    dummy.updateMatrix();
    amberStripInst.setMatrixAt(i, dummy.matrix);
  }
  amberStripInst.instanceMatrix.needsUpdate = true;
  plazaGroup.add(amberStripInst);

  group.add(plazaGroup);

  // ---------------------------------------------------------------------------
  // 2. FOUR FORTIFIED BRIDGEHEAD GATE ARCHES (N/W/S/E at r = 16.2) + SPOTLIGHTS
  // ---------------------------------------------------------------------------
  const gatesGroup = new THREE.Group();
  gatesGroup.name = 'BridgeheadGateArches';

  const gateDefs = [
    { name: 'EastGate', x: 16.2, z: 0, rotY: 0, accent: '#c084fc', phase: 0.0 },
    { name: 'NorthGate', x: 0, z: -16.2, rotY: Math.PI / 2, accent: '#93c5fd', phase: 1.55 },
    { name: 'WestGate', x: -16.2, z: 0, rotY: Math.PI, accent: '#4ade80', phase: 3.1 },
    { name: 'SouthGate', x: 0, z: 16.2, rotY: -Math.PI / 2, accent: '#f59e0b', phase: 4.65 }
  ];

  // Shared geometries for the 4 gate arches
  const pylonBaseGeo = new THREE.BoxGeometry(1.35, 1.1, 1.35);
  const pylonShaftGeo = new THREE.BoxGeometry(0.95, 3.3, 0.95);
  const pylonCapGeo = new THREE.BoxGeometry(1.22, 0.42, 1.22);
  const buttressGeo = new THREE.BoxGeometry(1.45, 1.5, 0.55);
  const lintelMainGeo = new THREE.BoxGeometry(1.05, 0.72, 5.4);
  const lintelCrownGeo = new THREE.BoxGeometry(0.75, 0.36, 4.4);
  const neonBarGeo = new THREE.BoxGeometry(1.12, 0.14, 4.2);
  const vStripGeo = new THREE.BoxGeometry(0.12, 2.2, 0.14);
  const chevronGeo = new THREE.OctahedronGeometry(0.26, 0);
  const turretBaseGeo = new THREE.CylinderGeometry(0.26, 0.32, 0.32, 6);
  const turretHeadGeo = new THREE.BoxGeometry(0.46, 0.32, 0.34);
  const lensGeo = new THREE.CylinderGeometry(0.14, 0.14, 0.08, 6);
  lensGeo.rotateZ(Math.PI / 2);

  // Volumetric spotlight cone geometry: tip at origin, extending along +X outward over the moat
  const coneLength = 10.5;
  const spotConeOuterGeo = new THREE.ConeGeometry(2.35, coneLength, 10, 1, true);
  spotConeOuterGeo.translate(0, -coneLength * 0.5, 0);
  spotConeOuterGeo.rotateZ(Math.PI / 2);

  const spotConeInnerGeo = new THREE.ConeGeometry(1.05, coneLength * 0.85, 8, 1, true);
  spotConeInnerGeo.translate(0, -coneLength * 0.425, 0);
  spotConeInnerGeo.rotateZ(Math.PI / 2);

  const spotlightPivots = [];
  const gateAccentMats = [];

  for (let i = 0; i < gateDefs.length; i++) {
    const def = gateDefs[i];
    const gate = new THREE.Group();
    gate.name = def.name;
    const gy = getY(def.x, def.z);
    gate.position.set(def.x, gy, def.z);
    gate.rotation.y = def.rotY;

    const accentMat = new THREE.MeshStandardMaterial({
      color: '#ffffff',
      emissive: def.accent,
      emissiveIntensity: 1.8,
      roughness: 0.25,
      flatShading: true
    });
    gateAccentMats.push({ mat: accentMat, phase: def.phase });

    // Left & right armored pylons spanning the 3.6m bridge deck
    const sides = [-2.25, 2.25];
    for (let s = 0; s < sides.length; s++) {
      const sz = sides[s];

      const base = new THREE.Mesh(pylonBaseGeo, matConcreteDark);
      base.position.set(0, 0.55, sz);
      base.castShadow = true;
      base.receiveShadow = true;
      gate.add(base);

      const shaft = new THREE.Mesh(pylonShaftGeo, matArmorSlate);
      shaft.position.set(0, 2.45, sz);
      shaft.castShadow = true;
      shaft.receiveShadow = true;
      gate.add(shaft);

      const cap = new THREE.Mesh(pylonCapGeo, matSteelTrim);
      cap.position.set(0, 4.2, sz);
      cap.castShadow = true;
      gate.add(cap);

      // Angled defensive wing / jersey barrier flanking each pylon
      const wing = new THREE.Mesh(buttressGeo, matConcreteDark);
      wing.position.set(-0.35, 0.72, sz + Math.sign(sz) * 0.95);
      wing.rotation.y = Math.sign(sz) * 0.48;
      wing.castShadow = true;
      wing.receiveShadow = true;
      gate.add(wing);

      // Vertical cyan strip on outer pylon face
      const vStrip = new THREE.Mesh(vStripGeo, matNeonCyan);
      vStrip.position.set(0.49, 2.4, sz);
      gate.add(vStrip);

      // Spotlight turret mounted atop each pylon cap
      const tBase = new THREE.Mesh(turretBaseGeo, matSteelTrim);
      tBase.position.set(0.15, 4.55, sz);
      gate.add(tBase);

      const pivot = new THREE.Group();
      pivot.position.set(0.15, 4.78, sz);

      const tHead = new THREE.Mesh(turretHeadGeo, matArmorSlate);
      tHead.castShadow = true;
      pivot.add(tHead);

      const lens = new THREE.Mesh(lensGeo, matLampBulb);
      lens.position.set(0.24, 0, 0);
      pivot.add(lens);

      const outerCone = new THREE.Mesh(spotConeOuterGeo, matSpotlightCone);
      outerCone.position.set(0.26, 0, 0);
      pivot.add(outerCone);

      const innerCone = new THREE.Mesh(spotConeInnerGeo, matSpotlightCore);
      innerCone.position.set(0.26, 0, 0);
      pivot.add(innerCone);

      // Aim outward & downward across the moat bridge
      const basePitch = -0.34;
      const baseYaw = s === 0 ? 0.16 : -0.16;
      pivot.rotation.set(0, baseYaw, basePitch);
      gate.add(pivot);

      spotlightPivots.push({
        pivot,
        baseYaw,
        basePitch,
        speed: 0.65 + (i % 2) * 0.14,
        phase: def.phase + s * 1.85,
        yawAmp: 0.42,
        pitchAmp: 0.08
      });
    }

    // Overhead fortified lintel & crown beam
    const lintel = new THREE.Mesh(lintelMainGeo, matArmorSlate);
    lintel.position.set(0, 4.18, 0);
    lintel.castShadow = true;
    lintel.receiveShadow = true;
    gate.add(lintel);

    const crown = new THREE.Mesh(lintelCrownGeo, matConcreteDark);
    crown.position.set(0, 4.68, 0);
    crown.castShadow = true;
    gate.add(crown);

    // Glowing Loop cyan neon bar along the arch fascia
    const neonBar = new THREE.Mesh(neonBarGeo, matNeonCyan);
    neonBar.position.set(0, 4.18, 0);
    gate.add(neonBar);

    // Biome-tinted directional beacon gem centered on the arch crown
    const chevron = new THREE.Mesh(chevronGeo, accentMat);
    chevron.position.set(0.45, 4.68, 0);
    gate.add(chevron);

    const chevronInner = new THREE.Mesh(chevronGeo, accentMat);
    chevronInner.position.set(-0.45, 4.68, 0);
    gate.add(chevronInner);

    gatesGroup.add(gate);
  }

  group.add(gatesGroup);

  // ---------------------------------------------------------------------------
  // 3. ROOFTOP BEACON LIGHTS ON DOWNTOWN TOWERS
  // ---------------------------------------------------------------------------
  const beaconsGroup = new THREE.Group();
  beaconsGroup.name = 'DowntownRooftopBeacons';

  // Aligned with the downtown GLB placements in design/index.html
  const towerBeacons = [
    { x: 0, z: 0, height: 16.5, color: '#38bdf8', scale: 1.55, speed: 2.0, phase: 0.0, spire: true },
    { x: -4.5, z: -3.5, height: 13.5, color: '#38bdf8', scale: 1.05, speed: 2.5, phase: 0.7, spire: false },
    { x: 4.8, z: -2.5, height: 12.0, color: '#38bdf8', scale: 1.0, speed: 2.3, phase: 1.4, spire: false },
    { x: -5.2, z: 4.2, height: 9.2, color: '#fb7185', scale: 0.9, speed: 3.1, phase: 2.1, spire: false },
    { x: 5.2, z: 4.5, height: 8.8, color: '#fb7185', scale: 0.9, speed: 2.9, phase: 2.8, spire: false },
    { x: 0.4, z: 6.8, height: 7.6, color: '#f59e0b', scale: 0.85, speed: 3.3, phase: 3.5, spire: false },
    { x: -0.8, z: -7.2, height: 8.4, color: '#fb7185', scale: 0.88, speed: 2.7, phase: 4.2, spire: false },
    { x: 9.2, z: 1.5, height: 4.6, color: '#22d3ee', scale: 0.7, speed: 3.6, phase: 4.9, spire: false },
    { x: -9.0, z: -1.2, height: 4.6, color: '#22d3ee', scale: 0.7, speed: 3.4, phase: 5.5, spire: false }
  ];

  const mastGeo = new THREE.CylinderGeometry(0.05, 0.1, 1.0, 5);
  const bulbGeo = new THREE.OctahedronGeometry(0.24, 0);
  const haloGeo = new THREE.SphereGeometry(0.55, 8, 6);
  const spireRingGeo = new THREE.TorusGeometry(0.85, 0.055, 5, 16);
  spireRingGeo.rotateX(Math.PI / 2);

  const animatedBeacons = [];

  for (let i = 0; i < towerBeacons.length; i++) {
    const b = towerBeacons[i];
    const bGroup = new THREE.Group();
    const roofY = getY(b.x, b.z) + b.height;
    bGroup.position.set(b.x, roofY, b.z);

    const mastH = b.spire ? 1.55 : 0.85;
    const mast = new THREE.Mesh(mastGeo, matSteelTrim);
    mast.scale.set(b.scale * 0.8, mastH, b.scale * 0.8);
    mast.position.y = mastH * 0.5;
    bGroup.add(mast);

    const bulbMat = new THREE.MeshStandardMaterial({
      color: '#ffffff',
      emissive: b.color,
      emissiveIntensity: 2.2,
      roughness: 0.15,
      flatShading: true
    });
    const bulb = new THREE.Mesh(bulbGeo, bulbMat);
    bulb.position.y = mastH + 0.15;
    bulb.scale.setScalar(b.scale);
    bGroup.add(bulb);

    const haloMat = new THREE.MeshBasicMaterial({
      color: b.color,
      transparent: true,
      opacity: 0.28,
      blending: THREE.AdditiveBlending,
      depthWrite: false
    });
    const halo = new THREE.Mesh(haloGeo, haloMat);
    halo.position.y = mastH + 0.15;
    halo.scale.setScalar(b.scale);
    bGroup.add(halo);

    let crownRing = null;
    if (b.spire) {
      crownRing = new THREE.Mesh(spireRingGeo, bulbMat);
      crownRing.position.y = mastH * 0.65;
      bGroup.add(crownRing);
    }

    beaconsGroup.add(bGroup);
    animatedBeacons.push({
      bulb,
      bulbMat,
      halo,
      haloMat,
      crownRing,
      baseScale: b.scale,
      speed: b.speed,
      phase: b.phase
    });
  }

  group.add(beaconsGroup);

  // ---------------------------------------------------------------------------
  // 4. STYLIZED STREETLAMP POSTS AROUND THE LOOP PERIMETER (Instanced)
  // ---------------------------------------------------------------------------
  const lampsGroup = new THREE.Group();
  lampsGroup.name = 'LoopPerimeterStreetlamps';

  const lampTransforms = [];
  const perimeterCount = 24;
  const perimeterRadius = 15.15;
  const bridgeClearanceAngle = 0.21; // Skip right in front of N/W/S/E bridge decks

  for (let i = 0; i < perimeterCount; i++) {
    const a = (i / perimeterCount) * Math.PI * 2;
    // Check angular distance to 0, PI/2, PI, 3*PI/2
    const modQuarter = Math.abs(((a + Math.PI / 4) % (Math.PI / 2)) - Math.PI / 4);
    if (modQuarter < bridgeClearanceAngle) continue;

    const lx = Math.cos(a) * perimeterRadius;
    const lz = Math.sin(a) * perimeterRadius;
    const ly = getY(lx, lz);
    // Point cantilever arm inward toward the Loop plaza
    lampTransforms.push({ x: lx, y: ly, z: lz, rotY: -a + Math.PI });
  }

  // Secondary inner boulevard lamps at r = 11.55 (8 diagonal positions, clear of towers)
  const innerAngles = [
    0.42, 1.15,
    Math.PI * 0.5 + 0.42, Math.PI * 0.5 + 1.15,
    Math.PI + 0.42, Math.PI + 1.15,
    Math.PI * 1.5 + 0.42, Math.PI * 1.5 + 1.15
  ];
  for (let i = 0; i < innerAngles.length; i++) {
    const a = innerAngles[i];
    const lx = Math.cos(a) * 11.55;
    const lz = Math.sin(a) * 11.55;
    const ly = getY(lx, lz);
    lampTransforms.push({ x: lx, y: ly, z: lz, rotY: -a + Math.PI });
  }

  const lampCount = lampTransforms.length;

  const plinthGeo = new THREE.CylinderGeometry(0.18, 0.24, 0.34, 6);
  const poleGeo = new THREE.CylinderGeometry(0.065, 0.1, 2.35, 6);
  const armGeo = new THREE.BoxGeometry(0.75, 0.08, 0.1);
  const hoodGeo = new THREE.ConeGeometry(0.24, 0.16, 6);
  const lanternGeo = new THREE.OctahedronGeometry(0.13, 0);
  const poolGeo = new THREE.CircleGeometry(1.15, 10);
  poolGeo.rotateX(-Math.PI / 2);

  const plinthInst = new THREE.InstancedMesh(plinthGeo, matConcreteDark, lampCount);
  const poleInst = new THREE.InstancedMesh(poleGeo, matSteelTrim, lampCount);
  const armInst = new THREE.InstancedMesh(armGeo, matArmorSlate, lampCount);
  const hoodInst = new THREE.InstancedMesh(hoodGeo, matArmorSlate, lampCount);
  const lanternInst = new THREE.InstancedMesh(lanternGeo, matLampBulb, lampCount);
  const poolInst = new THREE.InstancedMesh(poolGeo, matLampPool, lampCount);

  poleInst.castShadow = true;

  for (let i = 0; i < lampCount; i++) {
    const l = lampTransforms[i];
    const cos = Math.cos(-l.rotY);
    const sin = Math.sin(-l.rotY);

    // Base plinth
    dummy.position.set(l.x, l.y + 0.17, l.z);
    dummy.rotation.set(0, l.rotY, 0);
    dummy.scale.set(1, 1, 1);
    dummy.updateMatrix();
    plinthInst.setMatrixAt(i, dummy.matrix);

    // Pole
    dummy.position.set(l.x, l.y + 1.48, l.z);
    dummy.updateMatrix();
    poleInst.setMatrixAt(i, dummy.matrix);

    // Cantilever arm extending inward (+X in local space)
    const armOff = 0.34;
    dummy.position.set(l.x + cos * armOff, l.y + 2.6, l.z + sin * armOff);
    dummy.rotation.set(0, l.rotY, 0.12);
    dummy.updateMatrix();
    armInst.setMatrixAt(i, dummy.matrix);

    // Lamp hood
    const headOff = 0.64;
    const hx = l.x + cos * headOff;
    const hz = l.z + sin * headOff;
    dummy.position.set(hx, l.y + 2.62, hz);
    dummy.rotation.set(0, l.rotY, 0);
    dummy.updateMatrix();
    hoodInst.setMatrixAt(i, dummy.matrix);

    // Glowing lantern head
    dummy.position.set(hx, l.y + 2.46, hz);
    dummy.updateMatrix();
    lanternInst.setMatrixAt(i, dummy.matrix);

    // Ground light pool
    dummy.position.set(hx, getY(hx, hz) + 0.04, hz);
    dummy.rotation.set(0, 0, 0);
    dummy.updateMatrix();
    poolInst.setMatrixAt(i, dummy.matrix);
  }

  plinthInst.instanceMatrix.needsUpdate = true;
  poleInst.instanceMatrix.needsUpdate = true;
  armInst.instanceMatrix.needsUpdate = true;
  hoodInst.instanceMatrix.needsUpdate = true;
  lanternInst.instanceMatrix.needsUpdate = true;
  poolInst.instanceMatrix.needsUpdate = true;

  lampsGroup.add(plinthInst, poleInst, armInst, hoodInst, lanternInst, poolInst);
  group.add(lampsGroup);

  if (scene) {
    scene.add(group);
  }

  // ---------------------------------------------------------------------------
  // 5. ANIMATION UPDATE LOOP (Zero per-frame allocations)
  // ---------------------------------------------------------------------------
  function update(t) {
    const time = typeof t === 'number' ? t : 0;

    // Gently sweep bridgehead searchlights over the moat & bridge decks
    for (let i = 0; i < spotlightPivots.length; i++) {
      const s = spotlightPivots[i];
      const sweep = Math.sin(time * s.speed + s.phase);
      const nod = Math.cos(time * (s.speed * 0.72) + s.phase * 1.3);
      s.pivot.rotation.y = s.baseYaw + sweep * s.yawAmp;
      s.pivot.rotation.z = s.basePitch + nod * s.pitchAmp;
    }

    // Pulse rooftop tower beacons with staggered aviation cadence
    for (let i = 0; i < animatedBeacons.length; i++) {
      const b = animatedBeacons[i];
      const wave = 0.5 + 0.5 * Math.sin(time * b.speed + b.phase);
      const sharp = wave * wave; // Crisp beacon flash curve

      b.bulbMat.emissiveIntensity = 1.1 + sharp * 2.4;
      b.haloMat.opacity = 0.1 + sharp * 0.34;

      const hScale = b.baseScale * (0.85 + sharp * 0.55);
      b.halo.scale.setScalar(hScale);
      b.bulb.rotation.y = time * 1.1 + b.phase;

      if (b.crownRing) {
        const rScale = 0.94 + wave * 0.14;
        b.crownRing.scale.set(rScale, 1, rScale);
        b.crownRing.rotation.y = time * 0.6;
      }
    }

    // Subtle breathing glow on gate directional accents & plaza neon rings
    matNeonCyan.emissiveIntensity = 1.65 + Math.sin(time * 1.6) * 0.3;
    for (let i = 0; i < gateAccentMats.length; i++) {
      const g = gateAccentMats[i];
      g.mat.emissiveIntensity = 1.45 + Math.sin(time * 2.1 + g.phase) * 0.55;
    }
  }

  return { group, update };
}
