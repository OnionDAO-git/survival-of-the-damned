/**
 * Map Agent 8: River Moat, Bridges & Flank Landmarks
 * Polishes the Chicago River ring moat (r = 17..22), adds steel truss arches
 * over all 4 primary N/W/S/E bridges, and constructs stylized physical landmarks
 * for the 4 off-axis flank routes (NW zipline pylons, SW subway tunnel portal,
 * SE broken elevated rail ramp, NE canal sluice grate).
 */

// sampleWaterHeight(x, z, elapsedSeconds) returns the world-space water Y.
// Omitting it preserves the three-argument API with a calm, level water surface.
export function buildWaterAndBridges(THREE, scene, terrainHeight, sampleWaterHeight) {
  const group = new THREE.Group();
  group.name = 'water-and-bridges';

  const hasTerrain = typeof terrainHeight === 'function';
  const getH = hasTerrain ? terrainHeight : () => 0.9;
  const hasWaterSampler = typeof sampleWaterHeight === 'function';
  const UP = new THREE.Vector3(0, 1, 0);

  const ownedGeometries = [];
  const ownedMaterials = [];

  function trackGeo(geo) {
    ownedGeometries.push(geo);
    return geo;
  }

  function trackMat(mat) {
    ownedMaterials.push(mat);
    return mat;
  }

  // ---------------------------------------------------------------------------
  // Shared Materials
  // ---------------------------------------------------------------------------
  const darkSteelMat = trackMat(new THREE.MeshStandardMaterial({
    color: '#334155',
    roughness: 0.42,
    metalness: 0.68
  }));

  const weatheredSteelMat = trackMat(new THREE.MeshStandardMaterial({
    color: '#475569',
    roughness: 0.52,
    metalness: 0.58
  }));

  const rustSteelMat = trackMat(new THREE.MeshStandardMaterial({
    color: '#5c4338',
    roughness: 0.72,
    metalness: 0.45
  }));

  const concreteMat = trackMat(new THREE.MeshStandardMaterial({
    color: '#64748b',
    roughness: 0.88,
    metalness: 0.08
  }));

  const darkConcreteMat = trackMat(new THREE.MeshStandardMaterial({
    color: '#3b4454',
    roughness: 0.92,
    metalness: 0.05
  }));

  const tunnelVoidMat = trackMat(new THREE.MeshBasicMaterial({
    color: '#04070e'
  }));

  const woodTieMat = trackMat(new THREE.MeshStandardMaterial({
    color: '#4a3728',
    roughness: 0.9,
    metalness: 0.05
  }));

  const cableMat = trackMat(new THREE.MeshStandardMaterial({
    color: '#cbd5e1',
    roughness: 0.3,
    metalness: 0.85
  }));

  const cyanGlowMat = trackMat(new THREE.MeshStandardMaterial({
    color: '#bae6fd',
    emissive: '#38bdf8',
    emissiveIntensity: 1.8,
    roughness: 0.25
  }));

  const amberGlowMat = trackMat(new THREE.MeshStandardMaterial({
    color: '#fde68a',
    emissive: '#f59e0b',
    emissiveIntensity: 1.9,
    roughness: 0.25
  }));

  const sluiceGlowMat = trackMat(new THREE.MeshStandardMaterial({
    color: '#a7f3d0',
    emissive: '#10b981',
    emissiveIntensity: 1.7,
    roughness: 0.25
  }));

  const buoyBodyMat = trackMat(new THREE.MeshStandardMaterial({
    color: '#dc2626',
    roughness: 0.5,
    metalness: 0.25
  }));

  // ---------------------------------------------------------------------------
  // Geometry & Instanced Static-Strut Helpers
  // ---------------------------------------------------------------------------
  function enableShadows(mesh) {
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    return mesh;
  }

  // Unit-radius/height cylinders shared across all struts (eliminates ~350 unique geometries)
  const unitCyl5 = trackGeo(new THREE.CylinderGeometry(1, 1, 1, 5));
  const unitCyl6 = trackGeo(new THREE.CylinderGeometry(1, 1, 1, 6));
  const unitCyl8 = trackGeo(new THREE.CylinderGeometry(1, 1, 1, 8));

  // Static struts are batched into InstancedMeshes keyed by (material, radialSegments)
  // so 348 shadow-casting bridge/pylon/ramp struts collapse into just 3 draw calls!
  const strutBatches = new Map();
  const useInstancedStruts = typeof THREE.InstancedMesh === 'function';

  function getUnitCylinder(radialSegments) {
    if (radialSegments >= 8) return unitCyl8;
    if (radialSegments <= 5) return unitCyl5;
    return unitCyl6;
  }

  function addStrut(parent, a, b, radius, material, radialSegments = 6, dynamic = false) {
    const dx = b.x - a.x;
    const dy = b.y - a.y;
    const dz = b.z - a.z;
    const len = Math.hypot(dx, dy, dz);
    if (len < 1e-4) return null;

    if (!dynamic && useInstancedStruts) {
      const segBucket = radialSegments >= 8 ? 8 : 6;
      let matMap = strutBatches.get(material);
      if (!matMap) {
        matMap = new Map();
        strutBatches.set(material, matMap);
      }
      let list = matMap.get(segBucket);
      if (!list) {
        list = [];
        matMap.set(segBucket, list);
      }
      list.push({
        parent,
        ax: a.x, ay: a.y, az: a.z,
        bx: b.x, by: b.y, bz: b.z,
        radius
      });
      return null;
    }

    const dir = new THREE.Vector3(dx / len, dy / len, dz / len);
    const mesh = new THREE.Mesh(getUnitCylinder(radialSegments), material);
    mesh.position.set(a.x + dx * 0.5, a.y + dy * 0.5, a.z + dz * 0.5);
    mesh.quaternion.setFromUnitVectors(UP, dir);
    mesh.scale.set(radius, len, radius);
    enableShadows(mesh);
    parent.add(mesh);
    return mesh;
  }

  // ---------------------------------------------------------------------------
  // 1. CHICAGO RIVER RING MOAT POLISH (r = 17..22)
  // ---------------------------------------------------------------------------
  const riverGroup = new THREE.Group();
  riverGroup.name = 'river-moat-polish';
  group.add(riverGroup);

  const WATER_Y = -0.10;
  const wakeSpecs = [];
  const wakeTime = { value: 0 };

  function waterHeight(x, z, t) {
    if (!hasWaterSampler) return WATER_Y;
    const height = sampleWaterHeight(x, z, t);
    return Number.isFinite(height) ? height : WATER_Y;
  }

  // Collect short, broken downstream wake specs to merge into a single GPU mesh + shader.
  function createSurfaceWake(x, z, yaw, width, length, seed) {
    wakeSpecs.push({ x, z, yaw, width, length, seed });
  }

  // River navigation buoys along the moat (skipping the 4 cardinal bridge corridors)
  const animatedBuoys = [];
  const buoyAngles = [
    Math.PI * 0.17, Math.PI * 0.33,
    Math.PI * 0.67, Math.PI * 0.83,
    -Math.PI * 0.83, -Math.PI * 0.67,
    -Math.PI * 0.33, -Math.PI * 0.17
  ];

  // Shared buoy geometries (3 geometries instead of 24)
  const buoyFloatGeo = trackGeo(new THREE.CylinderGeometry(0.28, 0.34, 0.22, 8));
  const buoyMastGeo = trackGeo(new THREE.CylinderGeometry(0.05, 0.08, 0.55, 6));
  const buoyLampGeo = trackGeo(new THREE.SphereGeometry(0.09, 6, 6));

  buoyAngles.forEach((angle, idx) => {
    const r = idx % 2 === 0 ? 18.25 : 20.15;
    const bx = Math.cos(angle) * r;
    const bz = Math.sin(angle) * r;

    const buoy = new THREE.Group();
    buoy.position.set(bx, waterHeight(bx, bz, 0) + 0.06, bz);

    const floatBase = new THREE.Mesh(buoyFloatGeo, buoyBodyMat);
    buoy.add(floatBase);

    const mast = new THREE.Mesh(buoyMastGeo, darkSteelMat);
    mast.position.y = 0.36;
    buoy.add(mast);

    const lamp = new THREE.Mesh(buoyLampGeo, idx % 2 === 0 ? cyanGlowMat : amberGlowMat);
    lamp.position.y = 0.66;
    buoy.add(lamp);

    riverGroup.add(buoy);

    // The patch trails tangentially along the channel, never enclosing the buoy.
    const downstreamX = -Math.sin(angle);
    const downstreamZ = Math.cos(angle);
    createSurfaceWake(
      bx + downstreamX * 0.85, bz + downstreamZ * 0.85,
      -angle, 1.35, 1.7, idx * 3.17
    );
    animatedBuoys.push({
      buoy,
      x: bx,
      z: bz,
      xMin: bx - 0.28,
      xMax: bx + 0.28,
      zMin: bz - 0.28,
      zMax: bz + 0.28
    });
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
    { angle: 0,            name: 'east-fallout-bridge', accent: '#c084fc' },
    { angle: Math.PI / 2,  name: 'north-frost-bridge',  accent: '#93c5fd' },
    { angle: Math.PI,      name: 'west-wild-bridge',    accent: '#4ade80' },
    { angle: -Math.PI / 2, name: 'south-dune-bridge',   accent: '#f59e0b' }
  ];

  const archSpanStart = 15.2;
  const archSpanEnd = 23.2;
  const archSpanLen = archSpanEnd - archSpanStart;
  const deckTopY = 1.45;
  const archRise = 3.25; // Apex at y = 4.70 (clears deck & frames choke marker cleanly)
  const sideZ = 1.88;    // Straddles the existing glowing rails at z = ±1.70
  const archSteps = 8;

  // Shared bridge geometries across all 4 cardinal bridges (8 geometries instead of 88)
  const bridgePierGeo = trackGeo(new THREE.BoxGeometry(1.15, 2.8, 4.35));
  const bridgeCapGeo = trackGeo(new THREE.BoxGeometry(0.65, 0.45, 0.55));
  const bridgeCaissonGeo = trackGeo(new THREE.CylinderGeometry(0.32, 0.42, 2.5, 8));
  const bridgeBottomChordGeo = trackGeo(new THREE.BoxGeometry(archSpanLen + 0.3, 0.26, 0.24));
  const bridgeCrownBeamGeo = trackGeo(new THREE.BoxGeometry(0.42, 0.28, sideZ * 2 + 0.3));
  const bridgeBeaconBarGeo = trackGeo(new THREE.BoxGeometry(0.48, 0.14, sideZ * 1.65));
  const bridgePostGeo = trackGeo(new THREE.BoxGeometry(0.32, 1.55, 0.32));
  const bridgeCapLampGeo = trackGeo(new THREE.BoxGeometry(0.36, 0.18, 0.36));

  function archY(u) {
    return deckTopY + Math.sin(u * Math.PI) * archRise;
  }

  bridgeConfigs.forEach((cfg) => {
    const bGroup = new THREE.Group();
    bGroup.name = cfg.name;
    bGroup.rotation.y = cfg.angle;
    bridgesGroup.add(bGroup);

    const accentMat = trackMat(new THREE.MeshStandardMaterial({
      color: '#ffffff',
      emissive: cfg.accent,
      emissiveIntensity: 1.9,
      roughness: 0.25
    }));

    // Concrete abutments & underwater pier footings at both bridgeheads
    [archSpanStart + 0.1, archSpanEnd - 0.1].forEach((ax) => {
      const pier = enableShadows(new THREE.Mesh(bridgePierGeo, concreteMat));
      pier.position.set(ax, 0.05, 0);
      bGroup.add(pier);

      // Steel gusset pedestals on each corner of the abutment
      [-sideZ, sideZ].forEach((sz) => {
        const cap = enableShadows(new THREE.Mesh(bridgeCapGeo, darkSteelMat));
        cap.position.set(ax, deckTopY + 0.15, sz);
        bGroup.add(cap);
      });
    });

    // Twin mid-river concrete support caissons underneath the deck
    [17.6, 20.8].forEach((px) => {
      [-1.3, 1.3].forEach((pz) => {
        const caisson = enableShadows(new THREE.Mesh(bridgeCaissonGeo, darkConcreteMat));
        caisson.position.set(px, -0.35, pz);
        bGroup.add(caisson);
      });
    });

    // Build left & right parabolic steel truss arches + Warren web bracing
    const upperNodes = { left: [], right: [] };
    const lowerOffsetA = new THREE.Vector3();
    const lowerOffsetB = new THREE.Vector3();

    [-sideZ, sideZ].forEach((sz) => {
      const sideKey = sz < 0 ? 'left' : 'right';

      // Bottom longitudinal steel box-girder chord along deck edge
      const bottomChord = enableShadows(new THREE.Mesh(bridgeBottomChordGeo, darkSteelMat));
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
          lowerOffsetA.set(archPts[i].x, archPts[i].y - 0.45, archPts[i].z);
          lowerOffsetB.set(archPts[i + 1].x, archPts[i + 1].y - 0.45, archPts[i + 1].z);
          addStrut(bGroup, lowerOffsetA, lowerOffsetB, 0.075, weatheredSteelMat, 6);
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
    const crownBeam = enableShadows(new THREE.Mesh(bridgeCrownBeamGeo, darkSteelMat));
    crownBeam.position.set(crownX, crownY + 0.08, 0);
    bGroup.add(crownBeam);

    const beaconBar = new THREE.Mesh(bridgeBeaconBarGeo, accentMat);
    beaconBar.position.set(crownX, crownY + 0.25, 0);
    bGroup.add(beaconBar);

    // Bridgehead gate pylons at inner & outer entry with biome accent strips
    [archSpanStart - 0.15, archSpanEnd + 0.15].forEach((gx) => {
      [-sideZ, sideZ].forEach((gz) => {
        const post = enableShadows(new THREE.Mesh(bridgePostGeo, darkSteelMat));
        post.position.set(gx, deckTopY + 0.72, gz);
        bGroup.add(post);

        const capLamp = new THREE.Mesh(bridgeCapLampGeo, accentMat);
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

  // Shared zipline pylon geometries
  const pylonFootingGeo = trackGeo(new THREE.BoxGeometry(2.6, 0.9, 2.2));
  const pylonCrossArmGeo = trackGeo(new THREE.BoxGeometry(1.5, 0.28, 0.85));
  const pylonSheaveGeo = trackGeo(new THREE.CylinderGeometry(0.34, 0.34, 0.16, 12));
  const pylonBeaconGeo = trackGeo(new THREE.SphereGeometry(0.22, 8, 8));

  function buildZiplinePylon(x, z, baseY, height, yaw) {
    const pylon = new THREE.Group();
    pylon.position.set(x, baseY, z);
    pylon.rotation.y = yaw;

    // Concrete ice-anchor foundation slab
    const footing = enableShadows(new THREE.Mesh(pylonFootingGeo, concreteMat));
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
    const a0 = new THREE.Vector3();
    const a1 = new THREE.Vector3();
    const b1 = new THREE.Vector3();
    for (let tier = 0; tier < tiers; tier++) {
      const f0 = tier / tiers;
      const f1 = (tier + 1) / tiers;
      for (let i = 0; i < 4; i++) {
        const next = (i + 1) % 4;
        a0.copy(botCorners[i]).lerp(topCorners[i], f0);
        a1.copy(botCorners[i]).lerp(topCorners[i], f1);
        b1.copy(botCorners[next]).lerp(topCorners[next], f1);
        addStrut(pylon, a1, b1, 0.06, weatheredSteelMat, 5);
        addStrut(pylon, a0, b1, 0.045, weatheredSteelMat, 5);
      }
    }

    // Top crossarm gantry & pulley sheave wheel
    const crossArm = enableShadows(new THREE.Mesh(pylonCrossArmGeo, darkSteelMat));
    crossArm.position.y = height + 0.12;
    pylon.add(crossArm);

    const sheave = enableShadows(new THREE.Mesh(pylonSheaveGeo, rustSteelMat));
    sheave.rotation.z = Math.PI / 2;
    sheave.position.set(0, height + 0.42, 0);
    pylon.add(sheave);

    // Top beacon antenna
    const beacon = new THREE.Mesh(pylonBeaconGeo, cyanGlowMat);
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

  // Hoisted quadratic Bézier control scalars for zero-overhead inline trolley evaluation
  const zaX = zipAnchorA.x, zaY = zipAnchorA.y, zaZ = zipAnchorA.z;
  const zmX = zipMid.x,     zmY = zipMid.y,     zmZ = zipMid.z;
  const zbX = zipAnchorB.x, zbY = zipAnchorB.y, zbZ = zipAnchorB.z;

  const mainCable = new THREE.Mesh(
    trackGeo(new THREE.TubeGeometry(zipCurve, 28, 0.075, 6, false)),
    cableMat
  );
  nwGroup.add(mainCable);

  // Secondary parallel return/safety cable slightly above
  const upperCurve = new THREE.QuadraticBezierCurve3(
    new THREE.Vector3(zaX, zaY + 0.32, zaZ),
    new THREE.Vector3(zmX, zmY + 0.32, zmZ),
    new THREE.Vector3(zbX, zbY + 0.32, zbZ)
  );
  const safetyCable = new THREE.Mesh(
    trackGeo(new THREE.TubeGeometry(upperCurve, 24, 0.04, 5, false)),
    weatheredSteelMat
  );
  nwGroup.add(safetyCable);

  // Suspended zipline trolley assembly (animated gently along the cable in update(t))
  const trolleyGroup = new THREE.Group();
  trolleyGroup.rotation.y = zipYaw;
  const trolleyBody = enableShadows(
    new THREE.Mesh(trackGeo(new THREE.BoxGeometry(0.42, 0.28, 0.55)), darkSteelMat)
  );
  trolleyGroup.add(trolleyBody);

  const handleBar = enableShadows(
    new THREE.Mesh(trackGeo(new THREE.CylinderGeometry(0.05, 0.05, 0.85, 6)), amberGlowMat)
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
    5,
    true // dynamic child of trolleyGroup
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

  // Shared subway portal geometries (9 geometries instead of 24)
  const portalHeadwallGeo = trackGeo(new THREE.BoxGeometry(4.2, 2.9, 1.5));
  const portalCorniceGeo = trackGeo(new THREE.BoxGeometry(4.5, 0.35, 1.85));
  const portalWingGeo = trackGeo(new THREE.BoxGeometry(0.45, 1.6, 2.6));
  const portalArchVoidGeo = trackGeo(
    new THREE.CylinderGeometry(1.18, 1.18, 1.58, 14, 1, false, -Math.PI / 2, Math.PI)
  );
  const portalLowerVoidGeo = trackGeo(new THREE.BoxGeometry(2.36, 1.15, 1.58));
  const portalArchTrimGeo = trackGeo(new THREE.TorusGeometry(1.22, 0.14, 8, 18, Math.PI));
  const portalSignBackGeo = trackGeo(new THREE.BoxGeometry(2.7, 0.42, 0.16));
  const portalSignStripGeo = trackGeo(new THREE.BoxGeometry(2.3, 0.16, 0.18));
  const portalRailGeo = trackGeo(new THREE.BoxGeometry(0.1, 0.1, 2.4));

  function buildSubwayPortal(pos, facingYaw) {
    const portal = new THREE.Group();
    portal.position.copy(pos);
    portal.rotation.y = facingYaw;

    // Thick concrete portal headwall framing the tunnel mouth
    const headwall = enableShadows(new THREE.Mesh(portalHeadwallGeo, concreteMat));
    headwall.position.set(0, 1.25, 0);
    portal.add(headwall);

    // Concrete crown coping cornice
    const cornice = enableShadows(new THREE.Mesh(portalCorniceGeo, darkConcreteMat));
    cornice.position.set(0, 2.75, 0);
    portal.add(cornice);

    // Sloped concrete retaining wing-walls flanking the descent ramp
    [-1.85, 1.85].forEach((wx) => {
      const wing = enableShadows(new THREE.Mesh(portalWingGeo, darkConcreteMat));
      wing.position.set(wx, 0.65, 1.7);
      wing.rotation.x = 0.24;
      portal.add(wing);
    });

    // Recessed dark tunnel arch interior (semi-cylinder + rectangular lower throat)
    const archVoid = new THREE.Mesh(portalArchVoidGeo, tunnelVoidMat);
    archVoid.rotation.x = -Math.PI / 2;
    archVoid.position.set(0, 1.1, 0.04);
    portal.add(archVoid);

    const lowerVoid = new THREE.Mesh(portalLowerVoidGeo, tunnelVoidMat);
    lowerVoid.position.set(0, 0.52, 0.04);
    portal.add(lowerVoid);

    // Steel tunnel arch ring trim around the opening
    const archTrim = enableShadows(new THREE.Mesh(portalArchTrimGeo, rustSteelMat));
    archTrim.position.set(0, 1.1, 0.78);
    portal.add(archTrim);

    // Subway transit header placard + glowing cyan/amber strip light
    const signBack = enableShadows(new THREE.Mesh(portalSignBackGeo, darkSteelMat));
    signBack.position.set(0, 2.38, 0.82);
    portal.add(signBack);

    const signStrip = new THREE.Mesh(portalSignStripGeo, cyanGlowMat);
    signStrip.position.set(0, 2.38, 0.85);
    portal.add(signStrip);

    // Side safety railing along the ramp
    [-1.4, 1.4].forEach((rx) => {
      const rail = enableShadows(new THREE.Mesh(portalRailGeo, weatheredSteelMat));
      rail.position.set(rx, 1.15, 1.8);
      rail.rotation.x = 0.24;
      portal.add(rail);
    });

    swGroup.add(portal);
  }

  // Outer bank portal faces toward the river/Loop; inner Loop portal faces back toward Forest
  buildSubwayPortal(swOuterPos, swAxisAngle);
  buildSubwayPortal(swInnerPos, swAxisAngle + Math.PI);

  // Mid-river submerged tunnel air-vent caisson at (-18, 11)
  const swMidVent = new THREE.Group();
  swMidVent.position.set(-18, WATER_Y + 0.12, 11);
  const ventBase = enableShadows(
    new THREE.Mesh(trackGeo(new THREE.CylinderGeometry(0.82, 0.95, 1.35, 10)), darkConcreteMat)
  );
  ventBase.position.y = -0.1;
  swMidVent.add(ventBase);

  const ventGrate = enableShadows(
    new THREE.Mesh(trackGeo(new THREE.CylinderGeometry(0.68, 0.68, 0.14, 10)), rustSteelMat)
  );
  ventGrate.position.y = 0.62;
  swMidVent.add(ventGrate);

  const ventBeacon = new THREE.Mesh(
    trackGeo(new THREE.SphereGeometry(0.14, 8, 8)),
    amberGlowMat
  );
  ventBeacon.position.y = 0.82;
  swMidVent.add(ventBeacon);
  swGroup.add(swMidVent);

  const ventAngle = Math.atan2(11, -18);
  createSurfaceWake(
    -18 - Math.sin(ventAngle) * 1.15, 11 + Math.cos(ventAngle) * 1.15,
    -ventAngle, 2.2, 2.3, 27
  );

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

  // Shared broken rail ramp geometries
  const rampLenConst = 6.2;
  const rampGirderGeo = trackGeo(new THREE.BoxGeometry(0.28, 0.65, rampLenConst));
  const rampRailGeo = trackGeo(new THREE.BoxGeometry(0.12, 0.14, rampLenConst + 0.5));
  const rampDeckPlateGeo = trackGeo(new THREE.BoxGeometry(2.3, 0.22, rampLenConst));
  const rampTieGeo = trackGeo(new THREE.BoxGeometry(2.55, 0.12, 0.22));
  const rampStubShortGeo = trackGeo(new THREE.BoxGeometry(0.12, 0.18, 0.95));
  const rampStubLongGeo = trackGeo(new THREE.BoxGeometry(0.12, 0.18, 1.50));
  const rampBeaconGeo = trackGeo(new THREE.BoxGeometry(0.32, 0.24, 0.32));
  const rampTrestleCapGeo = trackGeo(new THREE.BoxGeometry(2.55, 0.32, 0.38));
  const unitBoxGeo = trackGeo(new THREE.BoxGeometry(1, 1, 1));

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
      const girder = enableShadows(new THREE.Mesh(rampGirderGeo, rustSteelMat));
      girder.position.set(gx, 0, rampLen * 0.5);
      deckGroup.add(girder);

      // Steel running rail on top of each girder
      const rail = enableShadows(new THREE.Mesh(rampRailGeo, cableMat));
      rail.position.set(gx * 0.72, 0.42, rampLen * 0.5 + 0.25);
      deckGroup.add(rail);
    });

    // Deck roadbed plate
    const deckPlate = enableShadows(new THREE.Mesh(rampDeckPlateGeo, darkSteelMat));
    deckPlate.position.set(0, 0.12, rampLen * 0.5);
    deckGroup.add(deckPlate);

    // Timber rail ties spaced along the deck
    const tieCount = 9;
    for (let i = 0; i < tieCount; i++) {
      const tz = (i + 0.5) * (rampLen / tieCount);
      const tie = enableShadows(new THREE.Mesh(rampTieGeo, woodTieMat));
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
      const isLong = idx % 2 === 1;
      const jaggedLen = isLong ? 1.50 : 0.95;
      const stub = enableShadows(
        new THREE.Mesh(isLong ? rampStubLongGeo : rampStubShortGeo, rustSteelMat)
      );
      stub.position.set(rx, 0.08 - (idx % 2) * 0.12, rampLen + jaggedLen * 0.42);
      stub.rotation.x = 0.18 + (idx % 3) * 0.12;
      stub.rotation.y = (idx - 1.5) * 0.1;
      deckGroup.add(stub);
    });

    // Hazard strobe beacon on the broken lip
    const lipBeacon = new THREE.Mesh(rampBeaconGeo, amberGlowMat);
    lipBeacon.position.set(1.15, 0.55, rampLen - 0.35);
    deckGroup.add(lipBeacon);

    ramp.add(deckGroup);

    // Steel H-frame trestle support bents anchored into the ground
    [0.35, 0.78].forEach((frac) => {
      const zOff = frac * rampLen;
      const h = 0.9 + frac * riseHeight;
      [-1.05, 1.05].forEach((px) => {
        const col = enableShadows(new THREE.Mesh(unitBoxGeo, weatheredSteelMat));
        col.scale.set(0.34, h + 1.1, 0.34);
        col.position.set(px, (h - 0.9) * 0.5, zOff);
        ramp.add(col);
      });
      // Crossbeam cap & X-brace between trestle legs
      const cap = enableShadows(new THREE.Mesh(rampTrestleCapGeo, darkSteelMat));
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
  buildBrokenRailRamp(seA, seYaw, rampLenConst, 3.6);
  buildBrokenRailRamp(seB, seYaw + Math.PI, rampLenConst, 3.4);

  // Fallen concrete/steel girder rubble in the gap below
  const gapFloorY = getH(seMidXZ.x, seMidXZ.y);
  const rubbleSpecs = [
    { dx: -0.9, dz:  0.6, sx: 1.5, sy: 0.45, sz: 0.9,  ry: 0.4,  rz: 0.15, mat: concreteMat },
    { dx:  0.8, dz: -0.5, sx: 2.2, sy: 0.28, sz: 0.38, ry: -0.7, rz: -0.2, mat: rustSteelMat },
    { dx:  0.1, dz:  0.2, sx: 1.1, sy: 0.52, sz: 0.85, ry: 1.1,  rz: 0.08, mat: darkConcreteMat }
  ];
  rubbleSpecs.forEach((rb) => {
    const chunk = enableShadows(new THREE.Mesh(unitBoxGeo, rb.mat));
    chunk.scale.set(rb.sx, rb.sy, rb.sz);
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
    new THREE.Mesh(trackGeo(new THREE.BoxGeometry(5.2, 3.2, 1.9)), concreteMat)
  );
  sluiceWall.position.set(0, 1.3, 0);
  sluice.add(sluiceWall);

  const sluiceButtressGeo = trackGeo(new THREE.BoxGeometry(0.75, 2.4, 3.4));
  [-2.35, 2.35].forEach((bx) => {
    const buttress = enableShadows(new THREE.Mesh(sluiceButtressGeo, darkConcreteMat));
    buttress.position.set(bx, 0.9, 0);
    sluice.add(buttress);
  });

  // Massive corrugated steel culvert pipe piercing the sluice weir
  const culvertOuter = enableShadows(
    new THREE.Mesh(
      trackGeo(new THREE.CylinderGeometry(1.42, 1.42, 5.4, 16, 1, true)),
      rustSteelMat
    )
  );
  culvertOuter.rotation.x = Math.PI / 2;
  culvertOuter.position.set(0, 1.05, 0);
  sluice.add(culvertOuter);

  // Corrugation ribs around the culvert pipe (shared torus)
  const culvertRibGeo = trackGeo(new THREE.TorusGeometry(1.44, 0.1, 8, 18));
  [-2.2, -1.5, 1.5, 2.2].forEach((cz) => {
    const rib = enableShadows(new THREE.Mesh(culvertRibGeo, darkSteelMat));
    rib.position.set(0, 1.05, cz);
    sluice.add(rib);
  });

  // Dark culvert interior core
  const culvertCore = new THREE.Mesh(
    trackGeo(new THREE.CylinderGeometry(1.26, 1.26, 5.2, 14)),
    tunnelVoidMat
  );
  culvertCore.rotation.x = Math.PI / 2;
  culvertCore.position.set(0, 1.05, 0);
  sluice.add(culvertCore);

  // Heavy iron sluice grates on both mouths (with 2 pried/bent bars for flank pass-through!)
  const grateFrameGeo = trackGeo(new THREE.TorusGeometry(1.32, 0.1, 8, 18));
  const grateHBarGeo = trackGeo(new THREE.CylinderGeometry(0.06, 0.06, 2.5, 6));
  [-2.62, 2.62].forEach((gz) => {
    const grateFrame = enableShadows(new THREE.Mesh(grateFrameGeo, darkSteelMat));
    grateFrame.position.set(0, 1.05, gz);
    sluice.add(grateFrame);

    // Vertical iron bars (reusing unitCyl6 via scale)
    for (let b = -3; b <= 3; b++) {
      const bx = b * 0.34;
      const maxH = Math.sqrt(Math.max(0.2, 1.3 * 1.3 - bx * bx)) * 2;
      const bar = enableShadows(new THREE.Mesh(unitCyl6, darkSteelMat));
      bar.scale.set(0.055, maxH, 0.055);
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
    const hBar = enableShadows(new THREE.Mesh(grateHBarGeo, weatheredSteelMat));
    hBar.rotation.z = Math.PI / 2;
    hBar.position.set(0, 1.55, gz);
    sluice.add(hBar);
  });

  // Overhead steel sluice gate hoist frame & handwheel valve
  const hoistLegGeo = trackGeo(new THREE.BoxGeometry(0.2, 1.85, 0.2));
  [-1.25, 1.25].forEach((hx) => {
    const hoistLeg = enableShadows(new THREE.Mesh(hoistLegGeo, darkSteelMat));
    hoistLeg.position.set(hx, 3.7, 0);
    sluice.add(hoistLeg);
  });
  const hoistTop = enableShadows(
    new THREE.Mesh(trackGeo(new THREE.BoxGeometry(2.9, 0.24, 0.35)), darkSteelMat)
  );
  hoistTop.position.set(0, 4.65, 0);
  sluice.add(hoistTop);

  const screwStem = enableShadows(
    new THREE.Mesh(trackGeo(new THREE.CylinderGeometry(0.08, 0.08, 1.9, 8)), cableMat)
  );
  screwStem.position.set(0, 4.15, 0);
  sluice.add(screwStem);

  const handWheel = enableShadows(
    new THREE.Mesh(trackGeo(new THREE.TorusGeometry(0.45, 0.06, 8, 16)), rustSteelMat)
  );
  handWheel.rotation.x = Math.PI / 2;
  handWheel.position.set(0, 5.05, 0);
  sluice.add(handWheel);

  // Industrial bulkhead lamp on the sluice headwall
  const sluiceLamp = new THREE.Mesh(
    trackGeo(new THREE.BoxGeometry(0.55, 0.24, 0.24)),
    sluiceGlowMat
  );
  sluiceLamp.position.set(0, 2.75, 1.02);
  sluice.add(sluiceLamp);

  // Restrained downstream wakes only where a sluice mouth actually meets water.
  // This landmark sits on high ground in the current map: do not draw floating
  // green churn on its dry concrete apron.
  [-3.2, 3.2].forEach((zOff, idx) => {
    const x = neMid.x + Math.sin(neYaw) * zOff;
    const z = neMid.z + Math.cos(neYaw) * zOff;
    if (getH(x, z) < waterHeight(x, z, 0)) {
      createSurfaceWake(x, z, neYaw + (zOff < 0 ? Math.PI : 0), 2.0, 2.6, 30 + idx);
    }
  });

  // ---------------------------------------------------------------------------
  // 3E. FINALIZE MERGED ORGANIC SURFACE WAKES (1 draw call + 1 shared shader)
  // ---------------------------------------------------------------------------
  let wakePosAttr = null;
  let wakePosArr = null;
  let wakeMesh = null;

  if (wakeSpecs.length > 0) {
    // 4x6 grid (35 verts per patch) gives 0.28m vertex spacing — far finer than the
    // 2.5m wave length while cutting CPU vertex draping by >3x vs 8x12 grids.
    const segW = 4;
    const segL = 6;
    const templatePlane = new THREE.PlaneGeometry(1, 1, segW, segL);
    templatePlane.rotateX(-Math.PI / 2);
    const basePos = templatePlane.attributes.position;
    const baseUv = templatePlane.attributes.uv;
    const baseIdx = templatePlane.index;
    const vertsPerPatch = basePos.count;
    const idxPerPatch = baseIdx.count;
    const patchCount = wakeSpecs.length;
    const totalVerts = vertsPerPatch * patchCount;
    const totalIndices = idxPerPatch * patchCount;

    const mergedPos = new Float32Array(totalVerts * 3);
    const mergedUv = new Float32Array(totalVerts * 2);
    const mergedBed = new Float32Array(totalVerts);
    const mergedSeed = new Float32Array(totalVerts);
    const mergedIdx = totalVerts > 65535
      ? new Uint32Array(totalIndices)
      : new Uint16Array(totalIndices);

    for (let p = 0; p < patchCount; p++) {
      const spec = wakeSpecs[p];
      const cosY = Math.cos(spec.yaw);
      const sinY = Math.sin(spec.yaw);
      const vOffset = p * vertsPerPatch;
      const iOffset = p * idxPerPatch;

      for (let v = 0; v < vertsPerPatch; v++) {
        const lx = basePos.getX(v) * spec.width;
        const lz = basePos.getZ(v) * spec.length;
        // Rotate around Y (matching Three.js BufferGeometry.rotateY) then translate
        const wx = lx * cosY + lz * sinY + spec.x;
        const wz = -lx * sinY + lz * cosY + spec.z;
        const vi = vOffset + v;

        mergedPos[vi * 3] = wx;
        mergedPos[vi * 3 + 1] = WATER_Y + 0.012;
        mergedPos[vi * 3 + 2] = wz;
        mergedUv[vi * 2] = baseUv.getX(v);
        mergedUv[vi * 2 + 1] = baseUv.getY(v);
        mergedBed[vi] = hasTerrain ? getH(wx, wz) : WATER_Y - 1;
        mergedSeed[vi] = spec.seed;
      }

      for (let k = 0; k < idxPerPatch; k++) {
        mergedIdx[iOffset + k] = baseIdx.getX(k) + vOffset;
      }
    }
    templatePlane.dispose();

    const wakeGeo = trackGeo(new THREE.BufferGeometry());
    wakePosAttr = new THREE.BufferAttribute(mergedPos, 3);
    if (hasWaterSampler && typeof wakePosAttr.setUsage === 'function') {
      wakePosAttr.setUsage(THREE.DynamicDrawUsage);
    }
    wakePosArr = mergedPos;
    wakeGeo.setAttribute('position', wakePosAttr);
    wakeGeo.setAttribute('uv', new THREE.BufferAttribute(mergedUv, 2));
    wakeGeo.setAttribute('bedHeight', new THREE.BufferAttribute(mergedBed, 1));
    wakeGeo.setAttribute('aSeed', new THREE.BufferAttribute(mergedSeed, 1));
    wakeGeo.setIndex(new THREE.BufferAttribute(mergedIdx, 1));

    const wakeMat = trackMat(new THREE.ShaderMaterial({
      uniforms: {
        uTime: wakeTime,
        uTint: { value: new THREE.Color('#788e87') }
      },
      vertexShader: `
        attribute float bedHeight;
        attribute float aSeed;
        varying vec2 vUv;
        varying float vDepth;
        varying float vSeed;
        void main() {
          vUv = uv;
          vDepth = position.y - bedHeight;
          vSeed = aSeed;
          gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
        }
      `,
      fragmentShader: `
        uniform float uTime;
        uniform vec3 uTint;
        varying vec2 vUv;
        varying float vDepth;
        varying float vSeed;
        float hash(vec2 p) {
          return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
        }
        float noise(vec2 p) {
          vec2 i = floor(p);
          vec2 f = fract(p);
          f = f * f * (3.0 - 2.0 * f);
          return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x),
                     mix(hash(i + vec2(0.0, 1.0)),
                         hash(i + vec2(1.0, 1.0)), f.x), f.y);
        }
        void main() {
          vec2 p = vec2((vUv.x - 0.5) * 2.0, 1.0 - vUv.y);
          vec2 drift = vec2(p.x * 5.0 + vSeed, p.y * 9.0 - uTime * 0.48);
          float breakup = noise(drift);
          float bend = (noise(drift * 0.56 + 7.3) - 0.5) * 0.14;
          float spread = 0.10 + p.y * 0.48;
          float strands = 1.0 - smoothstep(0.025, 0.12,
            abs(abs(p.x + bend) - spread));
          float fade = smoothstep(0.05, 0.22, p.y)
            * (1.0 - smoothstep(0.45, 1.0, p.y));
          float alpha = strands * fade * smoothstep(0.42, 0.72, breakup)
            * smoothstep(0.02, 0.18, vDepth) * 0.14;
          gl_FragColor = vec4(uTint, alpha);
          #include <tonemapping_fragment>
          #include <colorspace_fragment>
        }
      `,
      transparent: true,
      depthWrite: false,
      side: THREE.DoubleSide,
      blending: THREE.NormalBlending
    }));

    wakeMesh = new THREE.Mesh(wakeGeo, wakeMat);
    wakeMesh.name = 'organic-surface-wake';
    wakeMesh.frustumCulled = false;
    riverGroup.add(wakeMesh);
  }

  // ---------------------------------------------------------------------------
  // 3F. FINALIZE INSTANCED STATIC STRUTS & FREEZE STATIC MATRICES
  // ---------------------------------------------------------------------------
  // Compute world matrices once relative to `group` (at identity) BEFORE adding to scene
  group.updateMatrixWorld(true);

  if (useInstancedStruts && strutBatches.size > 0) {
    const _sDir = new THREE.Vector3();
    const _sMid = new THREE.Vector3();
    const _sScale = new THREE.Vector3();
    const _sQuat = new THREE.Quaternion();
    const _sLocal = new THREE.Matrix4();
    const _sWorld = new THREE.Matrix4();

    strutBatches.forEach((segMap, material) => {
      segMap.forEach((list, segBucket) => {
        if (list.length === 0) return;
        const inst = new THREE.InstancedMesh(getUnitCylinder(segBucket), material, list.length);
        inst.name = `batched-struts-${segBucket}`;
        inst.castShadow = true;
        inst.receiveShadow = true;
        for (let i = 0; i < list.length; i++) {
          const item = list[i];
          const dx = item.bx - item.ax;
          const dy = item.by - item.ay;
          const dz = item.bz - item.az;
          const len = Math.hypot(dx, dy, dz);
          _sDir.set(dx / len, dy / len, dz / len);
          _sMid.set(item.ax + dx * 0.5, item.ay + dy * 0.5, item.az + dz * 0.5);
          _sQuat.setFromUnitVectors(UP, _sDir);
          _sScale.set(item.radius, len, item.radius);
          _sLocal.compose(_sMid, _sQuat, _sScale);
          _sWorld.multiplyMatrices(item.parent.matrixWorld, _sLocal);
          inst.setMatrixAt(i, _sWorld);
        }
        inst.instanceMatrix.needsUpdate = true;
        if (typeof inst.computeBoundingSphere === 'function') {
          inst.computeBoundingSphere();
        }
        inst.matrixAutoUpdate = false;
        inst.updateMatrix();
        group.add(inst);
      });
    });
    strutBatches.clear();
  }

  // Freeze matrices on all static nodes so Three.js skips 500+ static matrix recomputes every frame
  group.traverse((obj) => {
    obj.updateMatrix();
    obj.matrixAutoUpdate = false;
  });

  // Add complete system group to scene
  if (scene && typeof scene.add === 'function') {
    scene.add(group);
  }

  // ---------------------------------------------------------------------------
  // 4. ANIMATION UPDATE LOOP (Zero per-frame allocations)
  // ---------------------------------------------------------------------------
  const surfaceNormal = new THREE.Vector3();
  const targetBuoyQuat = new THREE.Quaternion();
  let lastT = null;
  let disposed = false;

  function update(t) {
    if (disposed) return;
    const time = typeof t === 'number' && Number.isFinite(t) ? t : 0;
    if (lastT !== null && time === lastT) return;

    const rawDt = lastT === null ? 0 : time - lastT;
    const smoothBuoy = hasWaterSampler && rawDt > 0 && rawDt < 0.25;
    const buoyAlpha = smoothBuoy ? 1 - Math.exp(-rawDt * 14) : 1;
    lastT = time;

    wakeTime.value = time;

    // Drape the single merged wake mesh over the physical water surface (skipped if no sampler).
    if (hasWaterSampler && wakePosArr) {
      for (let k = 0, len = wakePosArr.length; k < len; k += 3) {
        wakePosArr[k + 1] = waterHeight(wakePosArr[k], wakePosArr[k + 2], time) + 0.012;
      }
      wakePosAttr.needsUpdate = true;
    }

    // Buoy heave and heel come from water height and its local slope, with subtle
    // critically-damped inertia across continuous frames for silky-smooth buoyancy.
    if (hasWaterSampler) {
      for (let i = 0; i < animatedBuoys.length; i++) {
        const b = animatedBuoys[i];
        const targetY = waterHeight(b.x, b.z, time) + 0.06;
        surfaceNormal.set(
          waterHeight(b.xMin, b.z, time) - waterHeight(b.xMax, b.z, time),
          0.56,
          waterHeight(b.x, b.zMin, time) - waterHeight(b.x, b.zMax, time)
        ).normalize();
        targetBuoyQuat.setFromUnitVectors(UP, surfaceNormal);

        if (smoothBuoy) {
          b.buoy.position.y += (targetY - b.buoy.position.y) * buoyAlpha;
          b.buoy.quaternion.slerp(targetBuoyQuat, buoyAlpha);
        } else {
          b.buoy.position.y = targetY;
          b.buoy.quaternion.copy(targetBuoyQuat);
        }
        b.buoy.updateMatrix();
      }
    }

    // Gentle idle glide & pendulum sway on the NW zipline trolley (inline Bézier, zero alloc)
    const zipPhase = time * 0.35;
    const zipU = 0.5 + Math.sin(zipPhase) * 0.28;
    const invU = 1 - zipU;
    const wA = invU * invU;
    const wM = 2 * invU * zipU;
    const wB = zipU * zipU;
    trolleyGroup.position.set(
      wA * zaX + wM * zmX + wB * zbX,
      wA * zaY + wM * zmY + wB * zbY,
      wA * zaZ + wM * zmZ + wB * zbZ
    );
    trolleyGroup.rotation.x = Math.cos(zipPhase) * 0.055;
    trolleyGroup.rotation.z = Math.sin(time * 1.6) * 0.075;
    trolleyGroup.updateMatrix();

    // Subtle zero-allocation atmospheric breathing on navigation beacons
    cyanGlowMat.emissiveIntensity = 1.7 + Math.sin(time * 1.8) * 0.22;
    amberGlowMat.emissiveIntensity = 1.8 + Math.sin(time * 2.2 + 1.1) * 0.24;
    sluiceGlowMat.emissiveIntensity = 1.6 + Math.sin(time * 1.5 + 2.2) * 0.18;
  }

  function dispose() {
    if (disposed) return;
    disposed = true;
    if (group.parent) {
      group.parent.remove(group);
    }
    for (let i = 0; i < ownedGeometries.length; i++) {
      ownedGeometries[i].dispose();
    }
    for (let i = 0; i < ownedMaterials.length; i++) {
      ownedMaterials[i].dispose();
    }
  }

  // Initialize animated positions at t = 0
  update(0);

  return { group, update, dispose };
}
