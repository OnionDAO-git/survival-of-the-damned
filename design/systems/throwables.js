// Survival of the Damned — 3D Arcing Throwables & Grenades System
// Zero external imports; receives THREE, scene, terrainHeight, vfxEngine, audioEngine.

export function createThrowablesSystem(
  THREE,
  scene,
  terrainHeight,
  vfxEngine,
  audioEngine
) {
  // ---------------------------------------------------------
  // 1. THROWABLE DEFINITIONS & CONSTANTS
  // ---------------------------------------------------------
  const THROWABLE_TYPES = [
    {
      id: 'frag',
      name: 'Frag Grenade',
      shortName: 'FRAG',
      color: '#f97316',
      colorHex: 0xf97316,
      radius: 7.5,
      damage: 65,
      knockback: 12,
      slowDuration: 0,
      slowFactor: 1.0,
      stunDuration: 0,
      burnDuration: 0,
      burnDps: 0,
      startingAmmo: 5,
      maxAmmo: 9,
      description: 'High-explosive fragmentation blast'
    },
    {
      id: 'flashbang',
      name: 'Flashbang',
      shortName: 'FLASH',
      color: '#e0f2fe',
      colorHex: 0xe0f2fe,
      radius: 9.5,
      damage: 15,
      knockback: 8,
      slowDuration: 3.5,
      slowFactor: 0.2,
      stunDuration: 3.5,
      burnDuration: 0,
      burnDps: 0,
      startingAmmo: 4,
      maxAmmo: 8,
      description: 'Concussive white-out flash that blinds & stuns nearby mobs'
    },
    {
      id: 'molotov',
      name: 'Molotov Cocktail',
      shortName: 'MOLOTOV',
      color: '#ef4444',
      colorHex: 0xef4444,
      radius: 6.5,
      damage: 45,
      knockback: 4,
      slowDuration: 0,
      slowFactor: 1.0,
      stunDuration: 0,
      burnDuration: 5.5,
      burnDps: 22,
      startingAmmo: 4,
      maxAmmo: 8,
      description: 'Shatters into a directional trail & wall of fire along the throw path'
    }
  ];

  const FUSE_DURATION = 1.1;
  const GRAVITY = 26.0;
  const DEFAULT_THROW_DIST = 13.5;
  const MIN_THROW_DIST = 5.5;
  const MAX_THROW_DIST = 19.0;
  const LAUNCH_VY = 8.4;
  const BOUNCE_RESTITUTION_Y = 0.42;
  const BOUNCE_DAMPING_XZ = 0.44;
  const GROUND_FRICTION = 5.5;
  const GRENADE_RADIUS = 0.24;
  const THROW_COOLDOWN = 0.22;
  const FRAG_REGEN_INTERVAL = 12.0;

  // ---------------------------------------------------------
  // 2. INTERNAL STATE & SCENE ROOT
  // ---------------------------------------------------------
  const root = new THREE.Group();
  root.name = 'ThrowablesSystemRoot';
  if (scene) scene.add(root);

  const ammoById = Object.create(null);
  for (let i = 0; i < THROWABLE_TYPES.length; i += 1) {
    const def = THROWABLE_TYPES[i];
    ammoById[def.id] = def.startingAmmo;
  }

  let activeIndex = 0;
  let throwCooldownTimer = 0;
  let fragRegenTimer = 0;
  let internalClock = 0;

  const activeGrenades = [];
  const activeZones = [];
  const activeBlasts = [];

  // ---------------------------------------------------------
  // 3. SHARED GEOMETRIES & BASE MATERIALS
  // ---------------------------------------------------------
  const sharedGeo = {
    fragBody: new THREE.OctahedronGeometry(0.24, 1),
    fragBand: new THREE.TorusGeometry(0.22, 0.045, 6, 12),
    cap: new THREE.CylinderGeometry(0.08, 0.1, 0.12, 8),
    lever: new THREE.BoxGeometry(0.05, 0.18, 0.08),
    beacon: new THREE.SphereGeometry(0.07, 8, 6),

    cryoCore: new THREE.CylinderGeometry(0.16, 0.16, 0.36, 6),
    cryoCap: new THREE.CylinderGeometry(0.19, 0.19, 0.07, 6),
    cryoFin: new THREE.BoxGeometry(0.38, 0.22, 0.04),

    thermiteBody: new THREE.CylinderGeometry(0.17, 0.18, 0.4, 8),
    thermiteRib: new THREE.TorusGeometry(0.18, 0.032, 6, 12),

    empCore: new THREE.IcosahedronGeometry(0.21, 0),
    empRing: new THREE.TorusGeometry(0.29, 0.032, 6, 16),

    glowHalo: new THREE.SphereGeometry(0.34, 10, 8),

    // Telegraph & ground zone geometries (XZ plane)
    outerRing: new THREE.RingGeometry(0.94, 1.0, 48),
    innerFill: new THREE.CircleGeometry(0.96, 36),
    fuseRing: new THREE.RingGeometry(0.88, 0.98, 40),
    hexRing: new THREE.RingGeometry(0.76, 0.83, 6),
    innerHexRing: new THREE.RingGeometry(0.46, 0.52, 6),
    burnRing: new THREE.RingGeometry(0.68, 1.0, 36),
    burnCore: new THREE.CircleGeometry(0.95, 32),

    // Detonation shockwave dome
    blastDome: new THREE.SphereGeometry(1.0, 18, 12, 0, Math.PI * 2, 0, Math.PI * 0.55),
    blastWave: new THREE.RingGeometry(0.75, 1.0, 40)
  };

  sharedGeo.outerRing.rotateX(-Math.PI / 2);
  sharedGeo.innerFill.rotateX(-Math.PI / 2);
  sharedGeo.fuseRing.rotateX(-Math.PI / 2);
  sharedGeo.hexRing.rotateX(-Math.PI / 2);
  sharedGeo.innerHexRing.rotateX(-Math.PI / 2);
  sharedGeo.burnRing.rotateX(-Math.PI / 2);
  sharedGeo.burnCore.rotateX(-Math.PI / 2);
  sharedGeo.blastWave.rotateX(-Math.PI / 2);

  const darkMetalMat = new THREE.MeshStandardMaterial({
    color: 0x262b33,
    roughness: 0.45,
    metalness: 0.72,
    flatShading: true
  });

  const oliveMetalMat = new THREE.MeshStandardMaterial({
    color: 0x3b473a,
    roughness: 0.55,
    metalness: 0.45,
    flatShading: true
  });

  const gunmetalMat = new THREE.MeshStandardMaterial({
    color: 0x1e293b,
    roughness: 0.38,
    metalness: 0.78,
    flatShading: true
  });

  // ---------------------------------------------------------
  // 4. SAFE HELPERS
  // ---------------------------------------------------------
  function sampleTerrainY(x, z) {
    if (typeof terrainHeight === 'function') {
      const h = terrainHeight(x, z);
      if (Number.isFinite(h)) return h;
    }
    return 0;
  }

  function readVec3(input, fallbackX = 0, fallbackY = 0, fallbackZ = 0) {
    if (!input) return { x: fallbackX, y: fallbackY, z: fallbackZ };
    if (Array.isArray(input)) {
      return {
        x: Number.isFinite(input[0]) ? input[0] : fallbackX,
        y: Number.isFinite(input[1]) ? input[1] : fallbackY,
        z: Number.isFinite(input[2]) ? input[2] : fallbackZ
      };
    }
    return {
      x: Number.isFinite(input.x) ? input.x : fallbackX,
      y: Number.isFinite(input.y) ? input.y : fallbackY,
      z: Number.isFinite(input.z) ? input.z : fallbackZ
    };
  }

  function resolveTypeIndex(typeIndex) {
    if (typeof typeIndex === 'number' && Number.isFinite(typeIndex)) {
      const idx = Math.floor(typeIndex);
      if (idx >= 0 && idx < THROWABLE_TYPES.length) return idx;
    }
    if (typeof typeIndex === 'string') {
      const lower = typeIndex.toLowerCase();
      for (let i = 0; i < THROWABLE_TYPES.length; i += 1) {
        if (THROWABLE_TYPES[i].id === lower) return i;
      }
    }
    return activeIndex;
  }

  function emitVfxBurst(pos, color, count) {
    if (!vfxEngine || typeof vfxEngine.spawnBurst !== 'function') return;
    try {
      vfxEngine.spawnBurst(pos, color, count);
    } catch (_) {}
  }

  function emitVfxRunePulse(pos, color, radius) {
    if (!vfxEngine || typeof vfxEngine.spawnRunePulse !== 'function') return;
    try {
      vfxEngine.spawnRunePulse(pos, color, radius);
    } catch (_) {}
  }

  function emitVfxTrail(pos, color) {
    if (!vfxEngine || typeof vfxEngine.spawnDashTrail !== 'function') return;
    try {
      vfxEngine.spawnDashTrail(pos, color);
    } catch (_) {}
  }

  function playExplosionAudio(typeId) {
    if (!audioEngine || typeof audioEngine.playExplosion !== 'function') return;
    try {
      audioEngine.playExplosion(typeId);
    } catch (_) {}
  }

  function playThrowAudio(typeId) {
    if (!audioEngine) return;
    try {
      if (typeof audioEngine.playThrow === 'function') {
        audioEngine.playThrow(typeId);
      } else if (typeof audioEngine.playDash === 'function') {
        audioEngine.playDash();
      }
    } catch (_) {}
  }

  // ---------------------------------------------------------
  // 5. LOW-POLY 3D GRENADE MESH BUILDER
  // ---------------------------------------------------------
  function buildGrenadeMesh(type) {
    const group = new THREE.Group();
    const disposables = [];

    const accentMat = new THREE.MeshStandardMaterial({
      color: type.colorHex,
      emissive: type.colorHex,
      emissiveIntensity: 0.9,
      roughness: 0.25,
      metalness: 0.3,
      flatShading: true
    });
    disposables.push(accentMat);

    const beaconMat = new THREE.MeshBasicMaterial({
      color: 0xffffff,
      transparent: true,
      opacity: 0.95
    });
    disposables.push(beaconMat);

    const haloMat = new THREE.MeshBasicMaterial({
      color: type.colorHex,
      transparent: true,
      opacity: 0.24,
      blending: THREE.AdditiveBlending,
      depthWrite: false
    });
    disposables.push(haloMat);

    if (type.id === 'frag') {
      const body = new THREE.Mesh(sharedGeo.fragBody, oliveMetalMat);
      body.scale.set(0.95, 1.15, 0.95);
      body.castShadow = true;
      group.add(body);

      const band = new THREE.Mesh(sharedGeo.fragBand, accentMat);
      band.rotation.x = Math.PI / 2;
      group.add(band);

      const cap = new THREE.Mesh(sharedGeo.cap, darkMetalMat);
      cap.position.y = 0.28;
      group.add(cap);

      const lever = new THREE.Mesh(sharedGeo.lever, darkMetalMat);
      lever.position.set(0.11, 0.24, 0);
      lever.rotation.z = -0.25;
      group.add(lever);
    } else if (type.id === 'cryo') {
      const core = new THREE.Mesh(sharedGeo.cryoCore, accentMat);
      core.castShadow = true;
      group.add(core);

      const topCap = new THREE.Mesh(sharedGeo.cryoCap, gunmetalMat);
      topCap.position.y = 0.2;
      group.add(topCap);

      const botCap = new THREE.Mesh(sharedGeo.cryoCap, gunmetalMat);
      botCap.position.y = -0.2;
      group.add(botCap);

      const finA = new THREE.Mesh(sharedGeo.cryoFin, darkMetalMat);
      group.add(finA);

      const finB = new THREE.Mesh(sharedGeo.cryoFin, darkMetalMat);
      finB.rotation.y = Math.PI / 2;
      group.add(finB);
    } else if (type.id === 'thermite') {
      const body = new THREE.Mesh(sharedGeo.thermiteBody, darkMetalMat);
      body.castShadow = true;
      group.add(body);

      const ribTop = new THREE.Mesh(sharedGeo.thermiteRib, accentMat);
      ribTop.rotation.x = Math.PI / 2;
      ribTop.position.y = 0.1;
      group.add(ribTop);

      const ribBot = new THREE.Mesh(sharedGeo.thermiteRib, accentMat);
      ribBot.rotation.x = Math.PI / 2;
      ribBot.position.y = -0.1;
      group.add(ribBot);

      const cap = new THREE.Mesh(sharedGeo.cap, gunmetalMat);
      cap.position.y = 0.25;
      group.add(cap);
    } else {
      // EMP / Seismic Charge
      const core = new THREE.Mesh(sharedGeo.empCore, gunmetalMat);
      core.castShadow = true;
      group.add(core);

      const ringA = new THREE.Mesh(sharedGeo.empRing, accentMat);
      ringA.rotation.x = Math.PI / 3;
      group.add(ringA);

      const ringB = new THREE.Mesh(sharedGeo.empRing, accentMat);
      ringB.rotation.x = -Math.PI / 3;
      ringB.rotation.y = Math.PI / 2;
      group.add(ringB);
    }

    const beacon = new THREE.Mesh(sharedGeo.beacon, beaconMat);
    beacon.position.y = 0.34;
    group.add(beacon);

    const halo = new THREE.Mesh(sharedGeo.glowHalo, haloMat);
    group.add(halo);

    return { group, accentMat, beaconMat, haloMat, beacon, halo, disposables };
  }

  // ---------------------------------------------------------
  // 6. MAGICKA 2-STYLE LANDING TELEGRAPH RING
  // ---------------------------------------------------------
  function buildTelegraph(type, x, z) {
    const group = new THREE.Group();
    const disposables = [];

    const outerMat = new THREE.MeshBasicMaterial({
      color: type.colorHex,
      transparent: true,
      opacity: 0.9,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
      side: THREE.DoubleSide
    });
    const fillMat = new THREE.MeshBasicMaterial({
      color: type.colorHex,
      transparent: true,
      opacity: 0.14,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
      side: THREE.DoubleSide
    });
    const fuseMat = new THREE.MeshBasicMaterial({
      color: 0xffffff,
      transparent: true,
      opacity: 0.72,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
      side: THREE.DoubleSide
    });
    const hexMat = new THREE.MeshBasicMaterial({
      color: type.colorHex,
      transparent: true,
      opacity: 0.58,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
      side: THREE.DoubleSide
    });

    disposables.push(outerMat, fillMat, fuseMat, hexMat);

    const outerMesh = new THREE.Mesh(sharedGeo.outerRing, outerMat);
    const fillMesh = new THREE.Mesh(sharedGeo.innerFill, fillMat);
    const fuseMesh = new THREE.Mesh(sharedGeo.fuseRing, fuseMat);
    const hexOuter = new THREE.Mesh(sharedGeo.hexRing, hexMat);
    const hexInner = new THREE.Mesh(sharedGeo.innerHexRing, hexMat);

    fillMesh.position.y = 0.01;
    hexOuter.position.y = 0.02;
    hexInner.position.y = 0.03;
    fuseMesh.position.y = 0.04;
    outerMesh.position.y = 0.05;

    fuseMesh.scale.set(0.1, 1, 0.1);

    group.add(fillMesh, hexOuter, hexInner, fuseMesh, outerMesh);
    group.scale.set(type.radius, 1, type.radius);
    group.position.set(x, sampleTerrainY(x, z) + 0.09, z);

    return {
      group,
      outerMat,
      fillMat,
      fuseMat,
      hexMat,
      fuseMesh,
      hexOuter,
      hexInner,
      disposables
    };
  }

  // ---------------------------------------------------------
  // 7. DETONATION SHOCKWAVE & LINGERING ZONES
  // ---------------------------------------------------------
  function spawnBlastVisual(pos, type) {
    const group = new THREE.Group();
    const disposables = [];

    const domeMat = new THREE.MeshBasicMaterial({
      color: type.colorHex,
      transparent: true,
      opacity: 0.45,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
      side: THREE.DoubleSide
    });
    const waveMat = new THREE.MeshBasicMaterial({
      color: 0xffffff,
      transparent: true,
      opacity: 0.85,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
      side: THREE.DoubleSide
    });
    disposables.push(domeMat, waveMat);

    const dome = new THREE.Mesh(sharedGeo.blastDome, domeMat);
    const wave = new THREE.Mesh(sharedGeo.blastWave, waveMat);
    wave.position.y = 0.1;

    group.add(dome, wave);
    group.position.set(pos.x, pos.y + 0.05, pos.z);
    group.scale.setScalar(0.35);
    root.add(group);

    activeBlasts.push({
      group,
      domeMat,
      waveMat,
      maxRadius: type.radius,
      age: 0,
      life: type.id === 'emp' ? 0.45 : 0.34,
      disposables
    });
  }

  function spawnLingeringZone(pos, type, dirX = 0, dirZ = 1) {
    if (type.id !== 'molotov') return;

    const isThermite = true;
    const duration = type.burnDuration;
    const group = new THREE.Group();
    const disposables = [];

    // Directional trail / wall of 7 burning flame nodes along the throw vector
    const ringMat = new THREE.MeshBasicMaterial({
      color: 0xf97316,
      transparent: true,
      opacity: 0.85,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
      side: THREE.DoubleSide
    });
    const coreMat = new THREE.MeshBasicMaterial({
      color: 0xef4444,
      transparent: true,
      opacity: 0.38,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
      side: THREE.DoubleSide
    });
    const runeMat = new THREE.MeshBasicMaterial({
      color: 0xfde047,
      transparent: true,
      opacity: 0.72,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
      side: THREE.DoubleSide
    });
    const flameGeo = new THREE.ConeGeometry(0.95, 2.5, 6);
    disposables.push(ringMat, coreMat, runeMat, flameGeo);

    const ring = new THREE.Group();
    const rune = new THREE.Group();
    const segCount = 7;
    const stepDist = 1.85;
    for (let s = -2; s < segCount - 2; s += 1) {
      const ox = dirX * s * stepDist;
      const oz = dirZ * s * stepDist;
      const gy = sampleTerrainY(pos.x + ox, pos.z + oz) - sampleTerrainY(pos.x, pos.z);

      const pool = new THREE.Mesh(sharedGeo.burnCore, coreMat);
      pool.scale.set(1.75, 1, 1.75);
      pool.position.set(ox, gy + 0.04, oz);
      group.add(pool);

      const flameOuter = new THREE.Mesh(flameGeo, ringMat);
      flameOuter.position.set(ox, gy + 1.15, oz);
      ring.add(flameOuter);

      const flameCore = new THREE.Mesh(flameGeo, runeMat);
      flameCore.scale.set(0.55, 0.7, 0.55);
      flameCore.position.set(ox, gy + 0.85, oz);
      rune.add(flameCore);
    }

    group.add(ring, rune);
    group.position.set(pos.x, sampleTerrainY(pos.x, pos.z) + 0.08, pos.z);
    root.add(group);

    activeZones.push({
      type,
      isThermite,
      pos: pos.clone(),
      group,
      ring,
      rune,
      ringMat,
      coreMat,
      runeMat,
      age: 0,
      duration,
      tickAccum: 0,
      vfxAccum: 0,
      disposables
    });
  }

  function disposeVisual(group, disposables) {
    if (group && group.parent) {
      group.parent.remove(group);
    }
    if (disposables) {
      for (let i = 0; i < disposables.length; i += 1) {
        if (disposables[i] && typeof disposables[i].dispose === 'function') {
          disposables[i].dispose();
        }
      }
    }
  }

  // ---------------------------------------------------------
  // 8. BALLISTIC PREDICTION FOR INITIAL TELEGRAPH PLACEMENT
  // ---------------------------------------------------------
  function predictLandingPos(startX, startY, startZ, vx, vy, vz) {
    let x = startX;
    let y = startY;
    let z = startZ;
    let curVx = vx;
    let curVy = vy;
    let curVz = vz;
    let bounced = false;
    const step = 0.04;

    for (let elapsed = 0; elapsed < FUSE_DURATION; elapsed += step) {
      curVy -= GRAVITY * step;
      x += curVx * step;
      y += curVy * step;
      z += curVz * step;

      const groundY = sampleTerrainY(x, z) + GRENADE_RADIUS;
      if (y <= groundY) {
        y = groundY;
        if (!bounced) {
          bounced = true;
          curVy = Math.abs(curVy) * BOUNCE_RESTITUTION_Y;
          curVx *= BOUNCE_DAMPING_XZ;
          curVz *= BOUNCE_DAMPING_XZ;
        } else {
          curVy = 0;
          const damp = Math.max(0, 1 - GROUND_FRICTION * step);
          curVx *= damp;
          curVz *= damp;
        }
      }
    }
    return { x, z };
  }

  // ---------------------------------------------------------
  // 9. PUBLIC API METHODS
  // ---------------------------------------------------------
  function throwGrenade(origin, targetDir, typeIndex) {
    if (throwCooldownTimer > 0) return null;

    const idx = resolveTypeIndex(typeIndex);
    const type = THROWABLE_TYPES[idx];
    if (!type || (ammoById[type.id] || 0) <= 0) {
      return null;
    }

    ammoById[type.id] -= 1;
    throwCooldownTimer = THROW_COOLDOWN;

    const orig = readVec3(origin, 0, 1.2, 0);
    const groundAtOrigin = sampleTerrainY(orig.x, orig.z);
    const startX = orig.x;
    const startY = orig.y <= groundAtOrigin + 0.35 ? groundAtOrigin + 1.15 : orig.y;
    const startZ = orig.z;

    const dirRaw = readVec3(targetDir, 0, 0, 1);
    const horizLen = Math.hypot(dirRaw.x, dirRaw.z);
    const dirX = horizLen > 1e-4 ? dirRaw.x / horizLen : 0;
    const dirZ = horizLen > 1e-4 ? dirRaw.z / horizLen : 1;

    // If caller passes a world offset vector (length > 1.5), aim toward that distance;
    // otherwise treat it as a unit direction and use the default throw distance.
    const desiredDist =
      horizLen > 1.5
        ? Math.min(MAX_THROW_DIST, Math.max(MIN_THROW_DIST, horizLen))
        : DEFAULT_THROW_DIST;

    // Flight time to first bounce ~0.65s + short post-bounce roll ~0.3s
    const horizSpeed = desiredDist / 0.85;
    const vx = dirX * horizSpeed;
    const vy = LAUNCH_VY;
    const vz = dirZ * horizSpeed;

    const predicted = predictLandingPos(startX, startY, startZ, vx, vy, vz);
    const visual = buildGrenadeMesh(type);
    visual.group.position.set(startX, startY, startZ);
    root.add(visual.group);

    const telegraph = buildTelegraph(type, predicted.x, predicted.z);
    root.add(telegraph.group);

    const grenade = {
      type,
      dirX,
      dirZ,
      pos: new THREE.Vector3(startX, startY, startZ),
      vel: new THREE.Vector3(vx, vy, vz),
      spin: new THREE.Vector3(
        6.5 + Math.random() * 4.0,
        4.0 + Math.random() * 4.0,
        (Math.random() - 0.5) * 6.0
      ),
      bounced: false,
      grounded: false,
      fuse: FUSE_DURATION,
      age: 0,
      trailAccum: 0,
      visual,
      telegraph
    };

    activeGrenades.push(grenade);
    playThrowAudio(type.id);

    return {
      type,
      remaining: ammoById[type.id],
      predictedLanding: new THREE.Vector3(
        predicted.x,
        sampleTerrainY(predicted.x, predicted.z),
        predicted.z
      )
    };
  }

  function cycleType() {
    activeIndex = (activeIndex + 1) % THROWABLE_TYPES.length;
    return getActiveType();
  }

  function getActiveType() {
    const def = THROWABLE_TYPES[activeIndex];
    return {
      ...def,
      index: activeIndex,
      ammo: ammoById[def.id] || 0,
      regenProgress:
        def.id === 'frag' && ammoById.frag === 0
          ? Math.min(1, fragRegenTimer / FRAG_REGEN_INTERVAL)
          : 0
    };
  }

  function getInventory() {
    return THROWABLE_TYPES.map((def, idx) => ({
      index: idx,
      id: def.id,
      name: def.name,
      shortName: def.shortName,
      color: def.color,
      colorHex: def.colorHex,
      radius: def.radius,
      damage: def.damage,
      knockback: def.knockback,
      ammo: ammoById[def.id] || 0,
      maxAmmo: def.maxAmmo,
      active: idx === activeIndex,
      regenProgress:
        def.id === 'frag' && ammoById.frag === 0
          ? Math.min(1, fragRegenTimer / FRAG_REGEN_INTERVAL)
          : 0
    }));
  }

  function addAmmo(typeId, amount = 1) {
    const idx = resolveTypeIndex(typeId);
    const def = THROWABLE_TYPES[idx];
    if (!def) return 0;

    // Ensure caller didn't pass an unknown string id that silently fell back to activeIndex
    if (typeof typeId === 'string' && def.id !== typeId.toLowerCase()) {
      return 0;
    }

    const delta = Number.isFinite(amount) ? Math.trunc(amount) : 1;
    const next = Math.max(0, Math.min(def.maxAmmo, (ammoById[def.id] || 0) + delta));
    ammoById[def.id] = next;
    if (def.id === 'frag' && next > 0) {
      fragRegenTimer = 0;
    }
    return next;
  }

  function detonateGrenade(g, onExplode) {
    const groundY = sampleTerrainY(g.pos.x, g.pos.z);
    const blastPos = new THREE.Vector3(g.pos.x, groundY, g.pos.z);
    const { type } = g;

    // Rich Magicka 2-style VFX burst & rune pulse
    const sparkCount = type.id === 'frag' ? 42 : type.id === 'emp' ? 46 : 36;
    emitVfxBurst(blastPos, type.color, sparkCount);
    emitVfxBurst(
      new THREE.Vector3(blastPos.x, blastPos.y + 0.6, blastPos.z),
      type.id === 'cryo' ? '#e0f2fe' : '#fef3c7',
      18
    );
    emitVfxRunePulse(blastPos, type.color, type.radius);
    if (type.id === 'emp') {
      emitVfxRunePulse(
        new THREE.Vector3(blastPos.x, blastPos.y + 0.25, blastPos.z),
        '#e9d5ff',
        type.radius * 0.65
      );
    }

    // 3D shockwave dome + lingering elemental zone
    spawnBlastVisual(blastPos, type);
    spawnLingeringZone(blastPos, type, g.dirX, g.dirZ);

    // Audio
    playExplosionAudio(type.id);

    // Gameplay callback for pve-combat.js
    if (typeof onExplode === 'function') {
      try {
        onExplode({
          pos: blastPos.clone(),
          radius: type.radius,
          damage: type.damage,
          knockback: type.knockback,
          type
        });
      } catch (_) {}
    }

    // Cleanup meshes
    disposeVisual(g.visual.group, g.visual.disposables);
    disposeVisual(g.telegraph.group, g.telegraph.disposables);
  }

  function update(dt, t, onExplode) {
    const step = Math.min(Math.max(Number.isFinite(dt) ? dt : 0, 0), 0.1);
    if (step <= 0) return;

    internalClock = Number.isFinite(t) ? t : internalClock + step;

    if (throwCooldownTimer > 0) {
      throwCooldownTimer = Math.max(0, throwCooldownTimer - step);
    }

    // Auto-regenerate 1 Frag every 12s when empty
    if ((ammoById.frag || 0) <= 0) {
      fragRegenTimer += step;
      if (fragRegenTimer >= FRAG_REGEN_INTERVAL) {
        ammoById.frag = 1;
        fragRegenTimer = 0;
      }
    } else {
      fragRegenTimer = 0;
    }

    // 1. Update active arcing grenades
    for (let i = activeGrenades.length - 1; i >= 0; i -= 1) {
      const g = activeGrenades[i];
      g.age += step;
      g.fuse -= step;

      // Physics step
      if (!g.grounded) {
        g.vel.y -= GRAVITY * step;
      }
      g.pos.x += g.vel.x * step;
      g.pos.y += g.vel.y * step;
      g.pos.z += g.vel.z * step;

      const groundY = sampleTerrainY(g.pos.x, g.pos.z) + GRENADE_RADIUS;
      if (g.pos.y <= groundY) {
        g.pos.y = groundY;
        if (!g.bounced) {
          // One crisp ground bounce
          g.bounced = true;
          g.vel.y = Math.max(2.6, Math.abs(g.vel.y) * BOUNCE_RESTITUTION_Y);
          g.vel.x *= BOUNCE_DAMPING_XZ;
          g.vel.z *= BOUNCE_DAMPING_XZ;
          g.spin.multiplyScalar(0.6);

          // Tiny impact spark puff on bounce
          emitVfxBurst(
            new THREE.Vector3(g.pos.x, groundY, g.pos.z),
            g.type.color,
            6
          );
        } else {
          g.grounded = true;
          g.vel.y = 0;
          const damp = Math.max(0, 1 - GROUND_FRICTION * step);
          g.vel.x *= damp;
          g.vel.z *= damp;
          g.spin.multiplyScalar(Math.max(0, 1 - 4.0 * step));
        }
      }

      // Sync 3D mesh & tumble
      g.visual.group.position.copy(g.pos);
      g.visual.group.rotation.x += g.spin.x * step;
      g.visual.group.rotation.y += g.spin.y * step;
      g.visual.group.rotation.z += g.spin.z * step;

      // Subtle flight trail motes while airborne
      if (!g.grounded) {
        g.trailAccum += step;
        if (g.trailAccum >= 0.09) {
          g.trailAccum = 0;
          emitVfxTrail(g.pos, g.type.color);
        }
      }

      // Fuse progress (0 -> 1)
      const progress = Math.min(1, Math.max(0, g.age / FUSE_DURATION));
      const blinkFreq = 8 + progress * 28;
      const blink = 0.5 + 0.5 * Math.sin(internalClock * blinkFreq);

      g.visual.beaconMat.opacity = 0.35 + blink * 0.65;
      g.visual.haloMat.opacity = 0.16 + progress * 0.28 + blink * 0.14;
      const haloScale = 0.85 + progress * 0.55 + blink * 0.2;
      g.visual.halo.scale.setScalar(haloScale);

      // Update Magicka 2-style landing telegraph ring
      const tele = g.telegraph;
      if (g.bounced) {
        // Smoothly lock telegraph onto actual resting position after bounce
        const lerpAlpha = Math.min(1, step * 10);
        tele.group.position.x += (g.pos.x - tele.group.position.x) * lerpAlpha;
        tele.group.position.z += (g.pos.z - tele.group.position.z) * lerpAlpha;
        tele.group.position.y =
          sampleTerrainY(tele.group.position.x, tele.group.position.z) + 0.09;
      }

      const fuseScale = 0.12 + progress * 0.88;
      tele.fuseMesh.scale.set(fuseScale, 1, fuseScale);
      tele.hexOuter.rotation.y += step * (1.2 + progress * 2.2);
      tele.hexInner.rotation.y -= step * (1.8 + progress * 2.8);

      const urgency = progress > 0.72 ? 0.5 + 0.5 * Math.sin(internalClock * 36) : 0;
      tele.outerMat.opacity = 0.68 + progress * 0.25 + urgency * 0.12;
      tele.fillMat.opacity = 0.1 + progress * 0.14 + urgency * 0.08;
      tele.fuseMat.opacity = 0.45 + progress * 0.45;
      tele.hexMat.opacity = 0.42 + progress * 0.38;

      if (g.fuse <= 0) {
        activeGrenades.splice(i, 1);
        detonateGrenade(g, onExplode);
      }
    }

    // 2. Update detonation shockwave domes
    for (let i = activeBlasts.length - 1; i >= 0; i -= 1) {
      const b = activeBlasts[i];
      b.age += step;
      const u = Math.min(1, b.age / b.life);
      const easeOut = 1 - Math.pow(1 - u, 3);
      const r = Math.max(0.3, easeOut * b.maxRadius);

      b.group.scale.set(r, r * (0.65 - u * 0.25), r);
      b.domeMat.opacity = (1 - u) * 0.42;
      b.waveMat.opacity = (1 - u) * 0.85;

      if (b.age >= b.life) {
        disposeVisual(b.group, b.disposables);
        activeBlasts.splice(i, 1);
      }
    }

    // 3. Update lingering elemental zones (Thermite burn ring & Cryo frost patch)
    for (let i = activeZones.length - 1; i >= 0; i -= 1) {
      const z = activeZones[i];
      z.age += step;
      const u = Math.min(1, z.age / z.duration);
      const fade = u > 0.75 ? Math.max(0, 1 - (u - 0.75) / 0.25) : 1;
      const pulse = 0.85 + 0.15 * Math.sin(internalClock * (z.isThermite ? 12 : 5));

      z.rune.rotation.y += step * (z.isThermite ? 1.4 : -0.6);
      z.ringMat.opacity = (z.isThermite ? 0.72 : 0.55) * fade * pulse;
      z.coreMat.opacity = (z.isThermite ? 0.25 : 0.18) * fade * pulse;
      z.runeMat.opacity = 0.48 * fade;

      if (z.isThermite) {
        // Periodic rising embers
        z.vfxAccum += step;
        if (z.vfxAccum >= 0.42 && fade > 0.2) {
          z.vfxAccum = 0;
          const angle = Math.random() * Math.PI * 2;
          const dist = Math.random() * z.type.radius * 0.75;
          const fx = z.pos.x + Math.cos(angle) * dist;
          const fz = z.pos.z + Math.sin(angle) * dist;
          emitVfxBurst(
            new THREE.Vector3(fx, sampleTerrainY(fx, fz) + 0.1, fz),
            '#f97316',
            8
          );
        }

        // Lingering burn damage ticks every 0.5s
        z.tickAccum += step;
        if (z.tickAccum >= 0.5 && typeof onExplode === 'function') {
          z.tickAccum -= 0.5;
          try {
            onExplode({
              pos: z.pos.clone(),
              radius: z.type.radius * 0.94,
              damage: Math.round(z.type.burnDps * 0.5),
              knockback: 0,
              type: { ...z.type, isBurnTick: true }
            });
          } catch (_) {}
        }
      }

      if (z.age >= z.duration) {
        disposeVisual(z.group, z.disposables);
        activeZones.splice(i, 1);
      }
    }
  }

  return {
    throwGrenade,
    cycleType,
    getActiveType,
    getInventory,
    addAmmo,
    update
  };
}
