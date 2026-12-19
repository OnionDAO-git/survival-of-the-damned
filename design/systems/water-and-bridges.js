/**
 * Map Agent 8: River Moat, Bridges & Flank Landmarks
 * Polishes the Chicago River ring moat (r = 17..22), adds steel truss arches
 * over all 4 primary N/W/S/E bridges, and constructs stylized physical landmarks
 * for the 4 off-axis flank routes (NW zipline pylons, SW subway tunnel portal,
 * SE broken elevated rail ramp, NE canal sluice grate).
 */

export function buildWaterAndBridges(THREE, scene, terrainHeight) {
  const group = new THREE.Group();
  group.name = 'water-and-bridges';

  const getH = typeof terrainHeight === 'function' ? terrainHeight : () => 0.9;
  const UP = new THREE.Vector3(0, 1, 0);

  // ---------------------------------------------------------------------------
  // Shared Materials
  // ---------------------------------------------------------------------------
  const darkSteelMat = new THREE.MeshStandardMaterial({
    color: '#334155',
    roughness: 0.42,
    metalness: 0.68
  });

  const weatheredSteelMat = new THREE.MeshStandardMaterial({
    color: '#475569',
    roughness: 0.52,
    metalness: 0.58
  });

  const rustSteelMat = new THREE.MeshStandardMaterial({
    color: '#5c4338',
    roughness: 0.72,
    metalness: 0.45
  });

  const concreteMat = new THREE.MeshStandardMaterial({
    color: '#64748b',
    roughness: 0.88,
    metalness: 0.08
  });

  const darkConcreteMat = new THREE.MeshStandardMaterial({
    color: '#3b4454',
    roughness: 0.92,
    metalness: 0.05
  });

  const tunnelVoidMat = new THREE.MeshBasicMaterial({
    color: '#04070e'
  });

  const woodTieMat = new THREE.MeshStandardMaterial({
    color: '#4a3728',
    roughness: 0.9,
    metalness: 0.05
  });

  const cableMat = new THREE.MeshStandardMaterial({
    color: '#cbd5e1',
    roughness: 0.3,
    metalness: 0.85
  });

  const cyanGlowMat = new THREE.MeshStandardMaterial({
    color: '#bae6fd',
    emissive: '#38bdf8',
    emissiveIntensity: 1.8,
    roughness: 0.25
  });

  const amberGlowMat = new THREE.MeshStandardMaterial({
    color: '#fde68a',
    emissive: '#f59e0b',
    emissiveIntensity: 1.9,
    roughness: 0.25
  });

  const sluiceGlowMat = new THREE.MeshStandardMaterial({
    color: '#a7f3d0',
    emissive: '#10b981',
    emissiveIntensity: 1.7,
    roughness: 0.25
  });

  // ---------------------------------------------------------------------------
  // Geometry Helpers
  // ---------------------------------------------------------------------------
  function enableShadows(mesh) {
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    return mesh;
  }

  function addStrut(parent, a, b, radius, material, radialSegments = 6) {
    const dir = new THREE.Vector3().subVectors(b, a);
    const len = dir.length();
    if (len < 1e-4) return null;
    const geo = new THREE.CylinderGeometry(radius, radius, len, radialSegments);
    const mesh = new THREE.Mesh(geo, material);
    mesh.position.copy(a).addScaledVector(dir, 0.5);
    mesh.quaternion.setFromUnitVectors(UP, dir.normalize());
    enableShadows(mesh);
    parent.add(mesh);
    return mesh;
  }

  function createRippleRing(innerR, outerR, color, baseOpacity, segments = 96, additive = false) {
    const geo = new THREE.RingGeometry(innerR, outerR, segments);
    geo.rotateX(-Math.PI / 2);
    const mat = new THREE.MeshBasicMaterial({
      color,
      transparent: true,
      opacity: baseOpacity,
      side: THREE.DoubleSide,
      depthWrite: false,
      blending: additive ? THREE.AdditiveBlending : THREE.NormalBlending
    });
    return new THREE.Mesh(geo, mat);
  }

  // ---------------------------------------------------------------------------
  // 1. CHICAGO RIVER RING MOAT POLISH (r = 17..22)
  // ---------------------------------------------------------------------------
  const riverGroup = new THREE.Group();
  riverGroup.name = 'river-moat-polish';
  group.add(riverGroup);

  const WATER_Y = -0.06;
  const animatedRipples = [];

  // Static shoreline foam collars right where water meets inner (r≈17.25) & outer (r≈21.25) banks
  const innerCollar = createRippleRing(17.15, 17.58, '#e0f2fe', 0.34, 112);
  innerCollar.position.y = WATER_Y;
  riverGroup.add(innerCollar);

  const outerCollar = createRippleRing(20.92, 21.38, '#e0f2fe', 0.30, 112);
  outerCollar.position.y = WATER_Y;
  riverGroup.add(outerCollar);

  // Inner riverbank expanding foam/ripple rings (3 staggered waves drifting outward)
  for (let i = 0; i < 3; i++) {
    const ring = createRippleRing(17.32, 17.66, '#bae6fd', 0.36, 96);
    ring.position.y = WATER_Y + 0.015 + i * 0.004;
    riverGroup.add(ring);
    animatedRipples.push({
      mesh: ring,
      mode: 'expandOut',
      phase: i / 3,
      speed: 0.24,
      minScale: 1.0,
      maxScale: 1.075,
      baseOpacity: 0.38
    });
  }

  // Outer riverbank pulsing/inward-drifting foam/ripple rings (3 staggered waves)
  for (let i = 0; i < 3; i++) {
    const ring = createRippleRing(20.82, 21.14, '#bae6fd', 0.34, 96);
    ring.position.y = WATER_Y + 0.015 + i * 0.004;
    riverGroup.add(ring);
    animatedRipples.push({
      mesh: ring,
      mode: 'contractIn',
      phase: (i + 0.5) / 3,
      speed: 0.22,
      minScale: 0.945,
      maxScale: 1.0,
      baseOpacity: 0.34
    });
  }

  // Mid-channel translucent current shimmer rings (r ≈ 18.6..19.9)
  const midSpecs = [
    { r0: 18.65, r1: 18.88, speed: 0.55, phase: 0.0, amp: 0.012, opacity: 0.22 },
    { r0: 19.55, r1: 19.80, speed: 0.45, phase: 1.7, amp: 0.014, opacity: 0.20 }
  ];
  midSpecs.forEach((spec, idx) => {
    const ring = createRippleRing(spec.r0, spec.r1, '#7dd3fc', spec.opacity, 96, true);
    ring.position.y = WATER_Y + 0.028 + idx * 0.004;
    riverGroup.add(ring);
    animatedRipples.push({
      mesh: ring,
      mode: 'breathe',
      phase: spec.phase,
      speed: spec.speed,
      amp: spec.amp,
      baseOpacity: spec.opacity
    });
  });

  // River navigation buoys along the moat (skipping the 4 cardinal bridge corridors)
  const animatedBuoys = [];
  const buoyAngles = [
    Math.PI * 0.17, Math.PI * 0.33,
    Math.PI * 0.67, Math.PI * 0.83,
    -Math.PI * 0.83, -Math.PI * 0.67,
    -Math.PI * 0.33, -Math.PI * 0.17
  ];
  const buoyBodyMat = new THREE.MeshStandardMaterial({
    color: '#dc2626',
    roughness: 0.5,
    metalness: 0.25
  });
  buoyAngles.forEach((angle, idx) => {
    const r = idx % 2 === 0 ? 18.25 : 20.15;
    const bx = Math.cos(angle) * r;
    const bz = Math.sin(angle) * r;

    const buoy = new THREE.Group();
    buoy.position.set(bx, WATER_Y + 0.06, bz);

    const floatBase = new THREE.Mesh(
      new THREE.CylinderGeometry(0.28, 0.34, 0.22, 8),
      buoyBodyMat
    );
    buoy.add(floatBase);

    const mast = new THREE.Mesh(
      new THREE.CylinderGeometry(0.05, 0.08, 0.55, 6),
      darkSteelMat
    );
    mast.position.y = 0.36;
    buoy.add(mast);

    const lamp = new THREE.Mesh(
      new THREE.SphereGeometry(0.09, 6, 6),
      idx % 2 === 0 ? cyanGlowMat : amberGlowMat
    );
    lamp.position.y = 0.66;
    buoy.add(lamp);

    riverGroup.add(buoy);

    // Local concentric ripple ring around each buoy
    const buoyRipple = createRippleRing(0.32, 0.46, '#e0f2fe', 0.32, 24);
    buoyRipple.position.set(bx, WATER_Y + 0.02, bz);
    riverGroup.add(buoyRipple);

    animatedBuoys.push({ buoy, ripple: buoyRipple, phase: idx * 0.9, baseY: WATER_Y + 0.06 });
  });

  // ---------------------------------------------------------------------------
  // 2. STEEL TRUSS ARCHES OVER ALL 4 PRIMARY N/W/S/E BRIDGES
  // ---------------------------------------------------------------------------
  // Existing decks in index.html: BoxGeometry(8.5, 0.6, 3.6) at local (19.2, 1.15, 0)
  // rotated by a in [0 (East), PI/2 (North), PI (West), -PI/2 (South)].
  const bridgesGroup = new THREE.Group();
  bridgesGroup.name = 'bridge-truss-arches';
  group.add(bridgesGroup);

  const bridgeConfigs = [
    { angle: 0,           name: 'east-fallout-bridge', accent: '#c084fc' },
    { angle: Math.PI / 2, name: 'north-frost-bridge',  accent: '#93c5fd' },
    { angle: Math.PI,     name: 'west-wild-bridge',    accent: '#4ade80' },
    { angle: -Math.PI / 2, name: 'south-dune-bridge',  accent: '#f59e0b' }
  ];

  const archSpanStart = 15.2;
  const archSpanEnd = 23.2;
  const archSpanLen = archSpanEnd - archSpanStart;
  const deckTopY = 1.45;
  const archRise = 3.25; // Apex at y = 4.70 (clears deck & frames choke marker cleanly)
  const sideZ = 1.88;    // Straddles the existing glowing rails at z = ±1.70
  const archSteps = 8;

  function archY(u) {
    return deckTopY + Math.sin(u * Math.PI) * archRise;
  }

  bridgeConfigs.forEach((cfg) => {
    const bGroup = new THREE.Group();
    bGroup.name = cfg.name;
    bGroup.rotation.y = cfg.angle;
    bridgesGroup.add(bGroup);

    const accentMat = new THREE.MeshStandardMaterial({
      color: '#ffffff',
      emissive: cfg.accent,
      emissiveIntensity: 1.9,
      roughness: 0.25
    });

    // Concrete abutments & underwater pier footings at both bridgeheads
    [archSpanStart + 0.1, archSpanEnd - 0.1].forEach((ax) => {
      const pier = enableShadows(
        new THREE.Mesh(new THREE.BoxGeometry(1.15, 2.8, 4.35), concreteMat)
      );
      pier.position.set(ax, 0.05, 0);
      bGroup.add(pier);

      // Steel gusset pedestals on each corner of the abutment
      [-sideZ, sideZ].forEach((sz) => {
        const cap = enableShadows(
          new THREE.Mesh(new THREE.BoxGeometry(0.65, 0.45, 0.55), darkSteelMat)
        );
        cap.position.set(ax, deckTopY + 0.15, sz);
        bGroup.add(cap);
      });
    });

    // Twin mid-river concrete support caissons underneath the deck
    [17.6, 20.8].forEach((px) => {
      [-1.3, 1.3].forEach((pz) => {
        const caisson = enableShadows(
          new THREE.Mesh(new THREE.CylinderGeometry(0.32, 0.42, 2.5, 8), darkConcreteMat)
        );
        caisson.position.set(px, -0.35, pz);
        bGroup.add(caisson);
      });
    });

    // Build left & right parabolic steel truss arches + Warren web bracing
    const upperNodes = { left: [], right: [] };

    [-sideZ, sideZ].forEach((sz) => {
      const sideKey = sz < 0 ? 'left' : 'right';

      // Bottom longitudinal steel box-girder chord along deck edge
      const bottomChord = enableShadows(
        new THREE.Mesh(new THREE.BoxGeometry(archSpanLen + 0.3, 0.26, 0.24), darkSteelMat)
      );
      bottomChord.position.set(19.2, deckTopY + 0.06, sz);
      bGroup.add(bottomChord);

      const archPts = [];
      const deckPts = [];
      for (let i = 0; i <= archSteps; i++) {
        const u = i / archSteps;
        const x = archSpanStart + u * archSpanLen;
        const y = archY(u);
        const pTop = new THREE.Vector3(x, y, sz);
        const pBot = new THREE.Vector3(x, deckTopY + 0.1, sz);
        archPts.push(pTop);
        deckPts.push(pBot);
        upperNodes[sideKey].push(pTop);
      }

      // Main arched steel rib segments + inner parallel double-chord for rich silhouette
      for (let i = 0; i < archSteps; i++) {
        addStrut(bGroup, archPts[i], archPts[i + 1], 0.13, darkSteelMat, 8);

        // Secondary lower arch rib offset slightly downward for truss depth
        if (i > 0 && i < archSteps - 1) {
          const pA = archPts[i].clone().add(new THREE.Vector3(0, -0.45, 0));
          const pB = archPts[i + 1].clone().add(new THREE.Vector3(0, -0.45, 0));
          addStrut(bGroup, pA, pB, 0.075, weatheredSteelMat, 6);
        }

        // Vertical hanger / post at interior nodes
        if (i > 0) {
          addStrut(bGroup, deckPts[i], archPts[i], 0.065, weatheredSteelMat, 6);
        }

        // Alternating Warren diagonal web struts
        if (i % 2 === 0) {
          addStrut(bGroup, deckPts[i], archPts[i + 1], 0.055, weatheredSteelMat, 6);
        } else {
          addStrut(bGroup, archPts[i], deckPts[i + 1], 0.055, weatheredSteelMat, 6);
        }
      }
    });

    // Overhead lateral cross-beams & X-bracing tying left and right arches together
    for (let i = 2; i <= archSteps - 2; i++) {
      const L = upperNodes.left[i];
      const R = upperNodes.right[i];
      addStrut(bGroup, L, R, 0.09, darkSteelMat, 6);

      if (i < archSteps - 2) {
        const Lnext = upperNodes.left[i + 1];
        const Rnext = upperNodes.right[i + 1];
        addStrut(bGroup, L, Rnext, 0.05, weatheredSteelMat, 6);
        addStrut(bGroup, R, Lnext, 0.05, weatheredSteelMat, 6);
      }
    }

    // Overhead bridgehead portal header + biome-colored beacon strip at the crown
    const crownX = 19.2;
    const crownY = archY(0.5);
    const crownBeam = enableShadows(
      new THREE.Mesh(new THREE.BoxGeometry(0.42, 0.28, sideZ * 2 + 0.3), darkSteelMat)
    );
    crownBeam.position.set(crownX, crownY + 0.08, 0);
    bGroup.add(crownBeam);

    const beaconBar = new THREE.Mesh(
      new THREE.BoxGeometry(0.48, 0.14, sideZ * 1.65),
      accentMat
    );
    beaconBar.position.set(crownX, crownY + 0.25, 0);
    bGroup.add(beaconBar);

    // Bridgehead gate pylons at inner & outer entry with biome accent strips
    [archSpanStart - 0.15, archSpanEnd + 0.15].forEach((gx) => {
      [-sideZ, sideZ].forEach((gz) => {
        const post = enableShadows(
          new THREE.Mesh(new THREE.BoxGeometry(0.32, 1.55, 0.32), darkSteelMat)
        );
        post.position.set(gx, deckTopY + 0.72, gz);
        bGroup.add(post);

        const capLamp = new THREE.Mesh(
          new THREE.BoxGeometry(0.36, 0.18, 0.36),
          accentMat
        );
        capLamp.position.set(gx, deckTopY + 1.55, gz);
        bGroup.add(capLamp);
      });
    });
  });

  // ---------------------------------------------------------------------------
  // 3. STYLIZED PHYSICAL LANDMARKS FOR THE 4 FLANK ROUTES
  // Matches exact FLANK_ROUTES coordinates from design/index.html:
  //   NW: [[-26, 2, -26], [-18, 8, -32], [-10, 3, -34]]
  //   SW: [[-25, 1.5, 14], [-18, 0.2, 11], [-12, 1.5, 8]]
  //   SE: [[18, 2, 26], [24, 7, 20], [30, 2, 14]]
  //   NE: [[26, 1.5, -18], [21, 0.4, -24], [14, 1.5, -28]]
  // ---------------------------------------------------------------------------
  const flanksGroup = new THREE.Group();
  flanksGroup.name = 'flank-landmarks';
  group.add(flanksGroup);

  // -------------------------------------------------------------------------
  // 3A. NW FLANK — ICE-SHELF ZIPLINE PYLONS
  // -------------------------------------------------------------------------
  const nwGroup = new THREE.Group();
  nwGroup.name = 'flank-nw-zipline';
  flanksGroup.add(nwGroup);

  const zipStartXZ = new THREE.Vector2(-26, -26);
  const zipEndXZ = new THREE.Vector2(-10, -34);
  const zipStartY = getH(zipStartXZ.x, zipStartXZ.y);
  const zipEndY = getH(zipEndXZ.x, zipEndXZ.y);
  const zipYaw = Math.atan2(zipEndXZ.x - zipStartXZ.x, zipEndXZ.y - zipStartXZ.y);

  function buildZiplinePylon(x, z, baseY, height, yaw) {
    const pylon = new THREE.Group();
    pylon.position.set(x, baseY, z);
    pylon.rotation.y = yaw;

    // Concrete ice-anchor foundation slab
    const footing = enableShadows(
      new THREE.Mesh(new THREE.BoxGeometry(2.6, 0.9, 2.2), concreteMat)
    );
    footing.position.y = 0.25;
    pylon.add(footing);

    // Tapered A-frame / 4-legged steel lattice legs
    const halfBaseX = 0.95;
    const halfBaseZ = 0.72;
    const halfTopX = 0.36;
    const halfTopZ = 0.28;

    const botCorners = [
      new THREE.Vector3(-halfBaseX, 0.55, -halfBaseZ),
      new THREE.Vector3( halfBaseX, 0.55, -halfBaseZ),
      new THREE.Vector3( halfBaseX, 0.55,  halfBaseZ),
      new THREE.Vector3(-halfBaseX, 0.55,  halfBaseZ)
    ];
    const topCorners = [
      new THREE.Vector3(-halfTopX, height, -halfTopZ),
      new THREE.Vector3( halfTopX, height, -halfTopZ),
      new THREE.Vector3( halfTopX, height,  halfTopZ),
      new THREE.Vector3(-halfTopX, height,  halfTopZ)
    ];

    for (let i = 0; i < 4; i++) {
      addStrut(pylon, botCorners[i], topCorners[i], 0.11, darkSteelMat, 6);
    }

    // Horizontal & diagonal X lattice bracing tiers
    const tiers = 3;
    for (let t = 0; t < tiers; t++) {
      const f0 = t / tiers;
      const f1 = (t + 1) / tiers;
      for (let i = 0; i < 4; i++) {
        const next = (i + 1) % 4;
        const a0 = botCorners[i].clone().lerp(topCorners[i], f0);
        const b0 = botCorners[next].clone().lerp(topCorners[next], f0);
        const a1 = botCorners[i].clone().lerp(topCorners[i], f1);
        const b1 = botCorners[next].clone().lerp(topCorners[next], f1);
        addStrut(pylon, a1, b1, 0.06, weatheredSteelMat, 5);
        addStrut(pylon, a0, b1, 0.045, weatheredSteelMat, 5);
      }
    }

    // Top crossarm gantry & pulley sheave wheel
    const crossArm = enableShadows(
      new THREE.Mesh(new THREE.BoxGeometry(1.5, 0.28, 0.85), darkSteelMat)
    );
    crossArm.position.y = height + 0.12;
    pylon.add(crossArm);

    const sheave = enableShadows(
      new THREE.Mesh(new THREE.CylinderGeometry(0.34, 0.34, 0.16, 12), rustSteelMat)
    );
    sheave.rotation.z = Math.PI / 2;
    sheave.position.set(0, height + 0.42, 0);
    pylon.add(sheave);

    // Top beacon antenna
    const beacon = new THREE.Mesh(new THREE.SphereGeometry(0.22, 8, 8), cyanGlowMat);
    beacon.position.set(0, height + 0.88, 0);
    pylon.add(beacon);

    nwGroup.add(pylon);
    return new THREE.Vector3(x, baseY + height + 0.42, z);
  }

  const zipAnchorA = buildZiplinePylon(zipStartXZ.x, zipStartXZ.y, zipStartY, 6.2, zipYaw);
  const zipAnchorB = buildZiplinePylon(zipEndXZ.x, zipEndXZ.y, zipEndY, 5.4, zipYaw + Math.PI);

  // Tensioned steel zipline cable + guide wire curving slightly across the ice shelf
  const zipMid = zipAnchorA.clone().lerp(zipAnchorB, 0.5);
  zipMid.y += 0.45; // Subtle tensioned arch/catenary alignment
  const zipCurve = new THREE.QuadraticBezierCurve3(zipAnchorA, zipMid, zipAnchorB);

  const mainCable = new THREE.Mesh(
    new THREE.TubeGeometry(zipCurve, 28, 0.075, 6, false),
    cableMat
  );
  nwGroup.add(mainCable);

  // Secondary parallel return/safety cable slightly above
  const upperCurve = new THREE.QuadraticBezierCurve3(
    zipAnchorA.clone().add(new THREE.Vector3(0, 0.32, 0)),
    zipMid.clone().add(new THREE.Vector3(0, 0.32, 0)),
    zipAnchorB.clone().add(new THREE.Vector3(0, 0.32, 0))
  );
  const safetyCable = new THREE.Mesh(
    new THREE.TubeGeometry(upperCurve, 24, 0.04, 5, false),
    weatheredSteelMat
  );
  nwGroup.add(safetyCable);

  // Suspended zipline trolley assembly (animated gently along the cable in update(t))
  const trolleyGroup = new THREE.Group();
  const trolleyBody = enableShadows(
    new THREE.Mesh(new THREE.BoxGeometry(0.42, 0.28, 0.55), darkSteelMat)
  );
  trolleyGroup.add(trolleyBody);

  const handleBar = enableShadows(
    new THREE.Mesh(new THREE.CylinderGeometry(0.05, 0.05, 0.85, 6), amberGlowMat)
  );
  handleBar.rotation.z = Math.PI / 2;
  handleBar.position.y = -0.65;
  trolleyGroup.add(handleBar);

  addStrut(
    trolleyGroup,
    new THREE.Vector3(0, -0.1, 0),
    new THREE.Vector3(0, -0.65, 0),
    0.045,
    cableMat,
    5
  );
  nwGroup.add(trolleyGroup);

  // -------------------------------------------------------------------------
  // 3B. SW FLANK — FLOODED SUBWAY TUNNEL PORTAL
  // -------------------------------------------------------------------------
  const swGroup = new THREE.Group();
  swGroup.name = 'flank-sw-subway-portal';
  flanksGroup.add(swGroup);

  const swOuterPos = new THREE.Vector3(-25, getH(-25, 14), 14);
  const swInnerPos = new THREE.Vector3(-12, getH(-12, 8), 8);
  const swAxisAngle = Math.atan2(swInnerPos.x - swOuterPos.x, swInnerPos.z - swOuterPos.z);

  function buildSubwayPortal(pos, facingYaw) {
    const portal = new THREE.Group();
    portal.position.copy(pos);
    portal.rotation.y = facingYaw;

    // Thick concrete portal headwall framing the tunnel mouth
    const headwall = enableShadows(
      new THREE.Mesh(new THREE.BoxGeometry(4.2, 2.9, 1.5), concreteMat)
    );
    headwall.position.set(0, 1.25, 0);
    portal.add(headwall);

    // Concrete crown coping cornice
    const cornice = enableShadows(
      new THREE.Mesh(new THREE.BoxGeometry(4.5, 0.35, 1.85), darkConcreteMat)
    );
    cornice.position.set(0, 2.75, 0);
    portal.add(cornice);

    // Sloped concrete retaining wing-walls flanking the descent ramp
    [-1.85, 1.85].forEach((wx) => {
      const wing = enableShadows(
        new THREE.Mesh(new THREE.BoxGeometry(0.45, 1.6, 2.6), darkConcreteMat)
      );
      wing.position.set(wx, 0.65, 1.7);
      wing.rotation.x = 0.24;
      portal.add(wing);
    });

    // Recessed dark tunnel arch interior (semi-cylinder + rectangular lower throat)
    const archVoid = new THREE.Mesh(
      new THREE.CylinderGeometry(1.18, 1.18, 1.58, 14, 1, false, -Math.PI / 2, Math.PI),
      tunnelVoidMat
    );
    archVoid.rotation.x = -Math.PI / 2;
    archVoid.position.set(0, 1.1, 0.04);
    portal.add(archVoid);

    const lowerVoid = new THREE.Mesh(
      new THREE.BoxGeometry(2.36, 1.15, 1.58),
      tunnelVoidMat
    );
    lowerVoid.position.set(0, 0.52, 0.04);
    portal.add(lowerVoid);

    // Steel tunnel arch ring trim around the opening
    const archTrim = enableShadows(
      new THREE.Mesh(
        new THREE.TorusGeometry(1.22, 0.14, 8, 18, Math.PI),
        rustSteelMat
      )
    );
    archTrim.position.set(0, 1.1, 0.78);
    portal.add(archTrim);

    // Subway transit header placard + glowing cyan/amber strip light
    const signBack = enableShadows(
      new THREE.Mesh(new THREE.BoxGeometry(2.7, 0.42, 0.16), darkSteelMat)
    );
    signBack.position.set(0, 2.38, 0.82);
    portal.add(signBack);

    const signStrip = new THREE.Mesh(
      new THREE.BoxGeometry(2.3, 0.16, 0.18),
      cyanGlowMat
    );
    signStrip.position.set(0, 2.38, 0.85);
    portal.add(signStrip);

    // Side safety railing along the ramp
    [-1.4, 1.4].forEach((rx) => {
      const rail = enableShadows(
        new THREE.Mesh(new THREE.BoxGeometry(0.1, 0.1, 2.4), weatheredSteelMat)
      );
      rail.position.set(rx, 1.15, 1.8);
      rail.rotation.x = 0.24;
      portal.add(rail);
    });

    swGroup.add(portal);
  }

  // Outer bank portal faces toward the river/Loop; inner Loop portal faces back toward Forest
  buildSubwayPortal(swOuterPos, swAxisAngle);
  buildSubwayPortal(swInnerPos, swAxisAngle + Math.PI);

  // Mid-river submerged tunnel air-vent caisson at (-18, 11) with water ripple
  const swMidVent = new THREE.Group();
  swMidVent.position.set(-18, WATER_Y + 0.12, 11);
  const ventBase = enableShadows(
    new THREE.Mesh(new THREE.CylinderGeometry(0.82, 0.95, 1.35, 10), darkConcreteMat)
  );
  ventBase.position.y = -0.1;
  swMidVent.add(ventBase);

  const ventGrate = enableShadows(
    new THREE.Mesh(new THREE.CylinderGeometry(0.68, 0.68, 0.14, 10), rustSteelMat)
  );
  ventGrate.position.y = 0.62;
  swMidVent.add(ventGrate);

  const ventBeacon = new THREE.Mesh(new THREE.SphereGeometry(0.14, 8, 8), amberGlowMat);
  ventBeacon.position.y = 0.82;
  swMidVent.add(ventBeacon);
  swGroup.add(swMidVent);

  const swVentRipple = createRippleRing(0.95, 1.25, '#bae6fd', 0.36, 32);
  swVentRipple.position.set(-18, WATER_Y + 0.025, 11);
  swGroup.add(swVentRipple);
  animatedRipples.push({
    mesh: swVentRipple,
    mode: 'expandOut',
    phase: 0.2,
    speed: 0.38,
    minScale: 0.95,
    maxScale: 1.55,
    baseOpacity: 0.38
  });

  // -------------------------------------------------------------------------
  // 3C. SE FLANK — BROKEN ELEVATED RAIL RAMP ("L" SPUR JUMP)
  // -------------------------------------------------------------------------
  const seGroup = new THREE.Group();
  seGroup.name = 'flank-se-broken-rail-ramp';
  flanksGroup.add(seGroup);

  const seA = new THREE.Vector3(18, getH(18, 26), 26);
  const seB = new THREE.Vector3(30, getH(30, 14), 14);
  const seMidXZ = new THREE.Vector2(24, 20);
  const seYaw = Math.atan2(seB.x - seA.x, seB.z - seA.z);

  function buildBrokenRailRamp(anchorPos, facingYaw, rampLen, riseHeight) {
    const ramp = new THREE.Group();
    ramp.position.copy(anchorPos);
    ramp.rotation.y = facingYaw;

    const pitch = Math.atan2(riseHeight, rampLen);
    const deckGroup = new THREE.Group();
    deckGroup.position.set(0, 0.9, 0);
    deckGroup.rotation.x = -pitch;

    // Main twin steel plate girders
    [-1.15, 1.15].forEach((gx) => {
      const girder = enableShadows(
        new THREE.Mesh(new THREE.BoxGeometry(0.28, 0.65, rampLen), rustSteelMat)
      );
      girder.position.set(gx, 0, rampLen * 0.5);
      deckGroup.add(girder);

      // Steel running rail on top of each girder
      const rail = enableShadows(
        new THREE.Mesh(new THREE.BoxGeometry(0.12, 0.14, rampLen + 0.5), cableMat)
      );
      rail.position.set(gx * 0.72, 0.42, rampLen * 0.5 + 0.25);
      deckGroup.add(rail);
    });

    // Deck roadbed plate
    const deckPlate = enableShadows(
      new THREE.Mesh(new THREE.BoxGeometry(2.3, 0.22, rampLen), darkSteelMat)
    );
    deckPlate.position.set(0, 0.12, rampLen * 0.5);
    deckGroup.add(deckPlate);

    // Timber rail ties spaced along the deck
    const tieCount = 9;
    for (let i = 0; i < tieCount; i++) {
      const tz = (i + 0.5) * (rampLen / tieCount);
      const tie = enableShadows(
        new THREE.Mesh(new THREE.BoxGeometry(2.55, 0.12, 0.22), woodTieMat)
      );
      tie.position.set(0, 0.28, tz);
      // Last tie slightly twisted at the sheared edge
      if (i === tieCount - 1) {
        tie.rotation.y = 0.22;
        tie.rotation.z = -0.09;
      }
      deckGroup.add(tie);
    }

    // Jagged snapped I-beams & exposed rebar jutting out past the sheared break
    [-0.95, -0.35, 0.4, 1.0].forEach((rx, idx) => {
      const jaggedLen = 0.95 + (idx % 2) * 0.55;
      const stub = enableShadows(
        new THREE.Mesh(new THREE.BoxGeometry(0.12, 0.18, jaggedLen), rustSteelMat)
      );
      stub.position.set(rx, 0.08 - (idx % 2) * 0.12, rampLen + jaggedLen * 0.42);
      stub.rotation.x = 0.18 + (idx % 3) * 0.12;
      stub.rotation.y = (idx - 1.5) * 0.1;
      deckGroup.add(stub);
    });

    // Hazard strobe beacon on the broken lip
    const lipBeacon = new THREE.Mesh(new THREE.BoxGeometry(0.32, 0.24, 0.32), amberGlowMat);
    lipBeacon.position.set(1.15, 0.55, rampLen - 0.35);
    deckGroup.add(lipBeacon);

    ramp.add(deckGroup);

    // Steel H-frame trestle support bents anchored into the ground
    [0.35, 0.78].forEach((frac) => {
      const zOff = frac * rampLen;
      const h = 0.9 + frac * riseHeight;
      [-1.05, 1.05].forEach((px) => {
        const col = enableShadows(
          new THREE.Mesh(new THREE.BoxGeometry(0.34, h + 1.1, 0.34), weatheredSteelMat)
        );
        col.position.set(px, (h - 0.9) * 0.5, zOff);
        ramp.add(col);
      });
      // Crossbeam cap & X-brace between trestle legs
      const cap = enableShadows(
        new THREE.Mesh(new THREE.BoxGeometry(2.55, 0.32, 0.38), darkSteelMat)
      );
      cap.position.set(0, h - 0.15, zOff);
      ramp.add(cap);

      addStrut(
        ramp,
        new THREE.Vector3(-1.05, 0.2, zOff),
        new THREE.Vector3(1.05, h - 0.2, zOff),
        0.06,
        weatheredSteelMat,
        5
      );
      addStrut(
        ramp,
        new THREE.Vector3(1.05, 0.2, zOff),
        new THREE.Vector3(-1.05, h - 0.2, zOff),
        0.06,
        weatheredSteelMat,
        5
      );
    });

    seGroup.add(ramp);
  }

  // Two broken ramp halves leaping across the gap around (24, 20)
  buildBrokenRailRamp(seA, seYaw, 6.2, 3.6);
  buildBrokenRailRamp(seB, seYaw + Math.PI, 6.2, 3.4);

  // Fallen concrete/steel girder rubble in the gap below
  const gapFloorY = getH(seMidXZ.x, seMidXZ.y);
  const rubbleSpecs = [
    { dx: -0.9, dz:  0.6, sx: 1.5, sy: 0.45, sz: 0.9, ry: 0.4,  rz: 0.15, mat: concreteMat },
    { dx:  0.8, dz: -0.5, sx: 2.2, sy: 0.28, sz: 0.38, ry: -0.7, rz: -0.2, mat: rustSteelMat },
    { dx:  0.1, dz:  0.2, sx: 1.1, sy: 0.52, sz: 0.85, ry: 1.1,  rz: 0.08, mat: darkConcreteMat }
  ];
  rubbleSpecs.forEach((rb) => {
    const chunk = enableShadows(
      new THREE.Mesh(new THREE.BoxGeometry(rb.sx, rb.sy, rb.sz), rb.mat)
    );
    chunk.position.set(seMidXZ.x + rb.dx, gapFloorY + rb.sy * 0.35, seMidXZ.y + rb.dz);
    chunk.rotation.set(0, rb.ry, rb.rz);
    seGroup.add(chunk);
  });

  // -------------------------------------------------------------------------
  // 3D. NE FLANK — CANAL SLUICE GRATE
  // -------------------------------------------------------------------------
  const neGroup = new THREE.Group();
  neGroup.name = 'flank-ne-canal-sluice';
  flanksGroup.add(neGroup);

  const neStart = new THREE.Vector3(26, getH(26, -18), -18);
  const neMid = new THREE.Vector3(21, getH(21, -24), -24);
  const neEnd = new THREE.Vector3(14, getH(14, -28), -28);
  const neYaw = Math.atan2(neEnd.x - neStart.x, neEnd.z - neStart.z);

  const sluice = new THREE.Group();
  sluice.position.set(neMid.x, Math.max(WATER_Y, neMid.y) - 0.1, neMid.z);
  sluice.rotation.y = neYaw;
  neGroup.add(sluice);

  // Heavy concrete spillway headwall & flanking buttresses
  const sluiceWall = enableShadows(
    new THREE.Mesh(new THREE.BoxGeometry(5.2, 3.2, 1.9), concreteMat)
  );
  sluiceWall.position.set(0, 1.3, 0);
  sluice.add(sluiceWall);

  [-2.35, 2.35].forEach((bx) => {
    const buttress = enableShadows(
      new THREE.Mesh(new THREE.BoxGeometry(0.75, 2.4, 3.4), darkConcreteMat)
    );
    buttress.position.set(bx, 0.9, 0);
    sluice.add(buttress);
  });

  // Massive corrugated steel culvert pipe piercing the sluice weir
  const culvertOuter = enableShadows(
    new THREE.Mesh(new THREE.CylinderGeometry(1.42, 1.42, 5.4, 16, 1, true), rustSteelMat)
  );
  culvertOuter.rotation.x = Math.PI / 2;
  culvertOuter.position.set(0, 1.05, 0);
  sluice.add(culvertOuter);

  // Corrugation ribs around the culvert pipe
  [-2.2, -1.5, 1.5, 2.2].forEach((cz) => {
    const rib = enableShadows(
      new THREE.Mesh(new THREE.TorusGeometry(1.44, 0.1, 8, 18), darkSteelMat)
    );
    rib.position.set(0, 1.05, cz);
    sluice.add(rib);
  });

  // Dark culvert interior core
  const culvertCore = new THREE.Mesh(
    new THREE.CylinderGeometry(1.26, 1.26, 5.2, 14),
    tunnelVoidMat
  );
  culvertCore.rotation.x = Math.PI / 2;
  culvertCore.position.set(0, 1.05, 0);
  sluice.add(culvertCore);

  // Heavy iron sluice grates on both mouths (with 2 pried/bent bars for flank pass-through!)
  [-2.62, 2.62].forEach((gz) => {
    const grateFrame = enableShadows(
      new THREE.Mesh(new THREE.TorusGeometry(1.32, 0.1, 8, 18), darkSteelMat)
    );
    grateFrame.position.set(0, 1.05, gz);
    sluice.add(grateFrame);

    // Vertical iron bars
    for (let b = -3; b <= 3; b++) {
      const bx = b * 0.34;
      const maxH = Math.sqrt(Math.max(0.2, 1.3 * 1.3 - bx * bx)) * 2;
      const bar = enableShadows(
        new THREE.Mesh(new THREE.CylinderGeometry(0.055, 0.055, maxH, 6), darkSteelMat)
      );
      bar.position.set(bx, 1.05, gz);
      // Bend the center-right bars outward to telegraph the stealth flank opening
      if (b === 0 || b === 1) {
        bar.rotation.z = b === 0 ? -0.34 : 0.38;
        bar.rotation.x = gz > 0 ? 0.28 : -0.28;
        bar.position.x += b === 0 ? -0.14 : 0.18;
      }
      sluice.add(bar);
    }

    // Horizontal locking cross-bar
    const hBar = enableShadows(
      new THREE.Mesh(new THREE.CylinderGeometry(0.06, 0.06, 2.5, 6), weatheredSteelMat)
    );
    hBar.rotation.z = Math.PI / 2;
    hBar.position.set(0, 1.55, gz);
    sluice.add(hBar);
  });

  // Overhead steel sluice gate hoist frame & handwheel valve
  [-1.25, 1.25].forEach((hx) => {
    const hoistLeg = enableShadows(
      new THREE.Mesh(new THREE.BoxGeometry(0.2, 1.85, 0.2), darkSteelMat)
    );
    hoistLeg.position.set(hx, 3.7, 0);
    sluice.add(hoistLeg);
  });
  const hoistTop = enableShadows(
    new THREE.Mesh(new THREE.BoxGeometry(2.9, 0.24, 0.35), darkSteelMat)
  );
  hoistTop.position.set(0, 4.65, 0);
  sluice.add(hoistTop);

  const screwStem = enableShadows(
    new THREE.Mesh(new THREE.CylinderGeometry(0.08, 0.08, 1.9, 8), cableMat)
  );
  screwStem.position.set(0, 4.15, 0);
  sluice.add(screwStem);

  const handWheel = enableShadows(
    new THREE.Mesh(new THREE.TorusGeometry(0.45, 0.06, 8, 16), rustSteelMat)
  );
  handWheel.rotation.x = Math.PI / 2;
  handWheel.position.set(0, 5.05, 0);
  sluice.add(handWheel);

  // Industrial bulkhead lamp on the sluice headwall
  const sluiceLamp = new THREE.Mesh(new THREE.BoxGeometry(0.55, 0.24, 0.24), sluiceGlowMat);
  sluiceLamp.position.set(0, 2.75, 1.02);
  sluice.add(sluiceLamp);

  // Animated water-churn ripple rings at both ends of the NE canal sluice
  [-3.2, 3.2].forEach((zOff, idx) => {
    const churn = createRippleRing(0.55, 0.95, '#a7f3d0', 0.32, 28);
    churn.position.set(0, 0.12, zOff);
    sluice.add(churn);
    animatedRipples.push({
      mesh: churn,
      mode: 'expandOut',
      phase: idx * 0.5,
      speed: 0.42,
      minScale: 0.85,
      maxScale: 1.5,
      baseOpacity: 0.32
    });
  });

  // Add complete system group to scene
  if (scene && typeof scene.add === 'function') {
    scene.add(group);
  }

  // ---------------------------------------------------------------------------
  // 4. ANIMATION UPDATE LOOP (Zero per-frame allocations)
  // ---------------------------------------------------------------------------
  const tmpZipPos = new THREE.Vector3();

  function update(t) {
    // Animate river foam & ripple rings gently expanding/pulsing
    for (let i = 0; i < animatedRipples.length; i++) {
      const r = animatedRipples[i];
      if (r.mode === 'expandOut') {
        const cycle = (((t * r.speed + r.phase) % 1) + 1) % 1;
        const s = r.minScale + (r.maxScale - r.minScale) * cycle;
        r.mesh.scale.set(s, 1, s);
        r.mesh.material.opacity = Math.sin(cycle * Math.PI) * r.baseOpacity;
      } else if (r.mode === 'contractIn') {
        const cycle = (((t * r.speed + r.phase) % 1) + 1) % 1;
        const s = r.maxScale - (r.maxScale - r.minScale) * cycle;
        r.mesh.scale.set(s, 1, s);
        r.mesh.material.opacity = Math.sin(cycle * Math.PI) * r.baseOpacity;
      } else {
        // Gentle mid-channel current breathing
        const wave = Math.sin(t * r.speed + r.phase);
        const s = 1.0 + wave * r.amp;
        r.mesh.scale.set(s, 1, s);
        r.mesh.material.opacity = r.baseOpacity * (0.65 + 0.35 * Math.cos(t * r.speed * 0.8 + r.phase));
      }
    }

    // Subtle bobbing on moat navigation buoys & local ripple rings
    for (let i = 0; i < animatedBuoys.length; i++) {
      const b = animatedBuoys[i];
      const bob = Math.sin(t * 1.8 + b.phase);
      b.buoy.position.y = b.baseY + bob * 0.05;
      b.buoy.rotation.z = Math.sin(t * 1.3 + b.phase) * 0.08;
      const rs = 1.0 + (bob * 0.5 + 0.5) * 0.35;
      b.ripple.scale.set(rs, 1, rs);
      b.ripple.material.opacity = 0.28 * (1.0 - (bob * 0.5 + 0.5) * 0.55);
    }

    // Gentle idle glide & sway on the NW zipline trolley
    const zipU = 0.5 + Math.sin(t * 0.35) * 0.28;
    zipCurve.getPoint(zipU, tmpZipPos);
    trolleyGroup.position.copy(tmpZipPos);
    trolleyGroup.rotation.y = zipYaw;
    trolleyGroup.rotation.z = Math.sin(t * 1.6) * 0.08;
  }

  // Initialize animated positions at t = 0
  update(0);

  return { group, update };
}
