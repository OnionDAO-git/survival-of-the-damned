// Survival of the Damned — Playable Isometric Character Controller (All 5 Zones)
// Zero external imports; receives THREE, scene, camera, controls, terrainHeight, vfxEngine, spawnPoints.

export function createPlayableController(
  THREE,
  scene,
  camera,
  controls,
  terrainHeight,
  vfxEngine,
  spawnPoints = []
) {
  // ---------------------------------------------------------
  // 1. CONSTANTS & ZONE SPAWNS
  // ---------------------------------------------------------
  const ISLAND_MAX_R = 57.6;
  const MOAT_INNER_R = 16.0;
  const MOAT_OUTER_R = 22.5;
  const BRIDGE_WIDTH = 4.2;
  const BRIDGE_HALF_W = BRIDGE_WIDTH * 0.5;
  const BRIDGE_DECK_Y = 1.45;

  const MOVE_SPEED = 11.5;
  const DASH_SPEED = 30.0;
  const DASH_DURATION = 0.22;
  const DASH_COOLDOWN = 1.6;
  const DASH_TRAIL_INTERVAL = 0.035;
  const PULSE_COOLDOWN = 0.55;
  const PICKUP_RADIUS = 2.8;

  const CAM_OFFSET = new THREE.Vector3(18, 22, 18);
  const WORLD_UP = new THREE.Vector3(0, 1, 0);

  const ZONE_SPAWNS = {
    loop: { x: 0, z: 10.5 },
    overview: { x: 0, z: 10.5 },
    forest: { x: -27, z: 3 },
    snow: { x: 0, z: -27 },
    desert: { x: 0, z: 27 },
    wasteland: { x: 27, z: 0 }
  };

  // ---------------------------------------------------------
  // 2. INTERNAL STATE
  // ---------------------------------------------------------
  let enabled = false;
  let accentColor = '#38bdf8';
  let equippedWeapon = null;

  const player = {
    x: ZONE_SPAWNS.loop.x,
    y: 0.9,
    z: ZONE_SPAWNS.loop.z,
    yaw: 0,
    speed: 0
  };

  let dashTimer = 0;
  let dashCooldown = 0;
  let dashTrailAccum = 0;
  const dashDir = new THREE.Vector3(0, 0, 1);

  let pulseCooldown = 0;
  let pulseFlash = 0;
  let walkCycle = 0;

  let charAnimFn = null;
  const respawnTimers = new Map();
  const keys = Object.create(null);

  const camLookTarget = new THREE.Vector3();
  const desiredCamPos = new THREE.Vector3();
  const desiredLookTarget = new THREE.Vector3();
  const camForward = new THREE.Vector3();
  const camRight = new THREE.Vector3();
  const moveDir = new THREE.Vector3();
  const raycaster = new THREE.Raycaster();
  const ndc = new THREE.Vector2();
  const groundPlane = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0);
  const rayHit = new THREE.Vector3();

  // ---------------------------------------------------------
  // 3. VFX HELPERS (SAFE WRAPPERS)
  // ---------------------------------------------------------
  function emitRunePulse(x, y, z, color, radius = 3.6) {
    if (!vfxEngine || typeof vfxEngine.spawnRunePulse !== 'function') return;
    try {
      vfxEngine.spawnRunePulse(new THREE.Vector3(x, y, z), color, radius);
    } catch (_) {}
  }

  function emitBurst(x, y, z, color, count = 22) {
    if (!vfxEngine || typeof vfxEngine.spawnBurst !== 'function') return;
    try {
      vfxEngine.spawnBurst(new THREE.Vector3(x, y, z), color, count);
    } catch (_) {}
  }

  function emitDashTrail(x, y, z, color) {
    if (!vfxEngine || typeof vfxEngine.spawnDashTrail !== 'function') return;
    try {
      vfxEngine.spawnDashTrail(new THREE.Vector3(x, y, z), color);
    } catch (_) {}
  }

  // ---------------------------------------------------------
  // 4. PLAYER RIG & DEFAULT PROCEDURAL SURVIVOR
  // ---------------------------------------------------------
  const playerRoot = new THREE.Group();
  playerRoot.name = 'PlayableCharacterRoot';
  playerRoot.visible = false;

  const charHolder = new THREE.Group();
  playerRoot.add(charHolder);

  // Magicka-style ground rune ring beneath the character
  const ringMat = new THREE.MeshBasicMaterial({
    color: accentColor,
    transparent: true,
    opacity: 0.72,
    side: THREE.DoubleSide,
    depthWrite: false
  });
  const ringMesh = new THREE.Mesh(new THREE.RingGeometry(0.95, 1.22, 32), ringMat);
  ringMesh.rotation.x = -Math.PI / 2;
  ringMesh.position.y = 0.08;
  playerRoot.add(ringMesh);

  const innerRingMat = new THREE.MeshBasicMaterial({
    color: accentColor,
    transparent: true,
    opacity: 0.35,
    side: THREE.DoubleSide,
    depthWrite: false
  });
  const innerRingMesh = new THREE.Mesh(new THREE.RingGeometry(0.55, 0.66, 24), innerRingMat);
  innerRingMesh.rotation.x = -Math.PI / 2;
  innerRingMesh.position.y = 0.07;
  playerRoot.add(innerRingMesh);

  // Subtle readable beacon light around player
  const playerLight = new THREE.PointLight(accentColor, 6, 12, 1.6);
  playerLight.position.set(0, 2.2, 0);
  playerRoot.add(playerLight);

  function buildFallbackCharacter(color) {
    const g = new THREE.Group();
    const bodyMat = new THREE.MeshStandardMaterial({
      color: '#1e293b',
      roughness: 0.6,
      metalness: 0.25
    });
    const trimMat = new THREE.MeshStandardMaterial({
      color,
      emissive: color,
      emissiveIntensity: 0.9,
      roughness: 0.35
    });
    const skinMat = new THREE.MeshStandardMaterial({
      color: '#d8b496',
      roughness: 0.75
    });

    const torso = new THREE.Mesh(new THREE.CapsuleGeometry(0.36, 0.68, 6, 12), bodyMat);
    torso.position.y = 1.05;
    torso.castShadow = true;
    g.add(torso);

    const head = new THREE.Mesh(new THREE.SphereGeometry(0.28, 12, 10), skinMat);
    head.position.y = 1.78;
    head.castShadow = true;
    g.add(head);

    const visor = new THREE.Mesh(new THREE.BoxGeometry(0.36, 0.12, 0.18), trimMat);
    visor.position.set(0, 1.82, 0.22);
    g.add(visor);

    const pack = new THREE.Mesh(new THREE.BoxGeometry(0.42, 0.5, 0.24), bodyMat);
    pack.position.set(0, 1.15, -0.32);
    pack.castShadow = true;
    g.add(pack);

    const stripe = new THREE.Mesh(new THREE.BoxGeometry(0.44, 0.1, 0.26), trimMat);
    stripe.position.set(0, 1.28, -0.32);
    g.add(stripe);

    return g;
  }

  function clearCharHolder() {
    while (charHolder.children.length > 0) {
      charHolder.remove(charHolder.children[0]);
    }
    charAnimFn = null;
  }

  function setCharacter(charFactory, nextAccentColor) {
    if (nextAccentColor) {
      accentColor = nextAccentColor;
      ringMat.color.set(accentColor);
      innerRingMat.color.set(accentColor);
      playerLight.color.set(accentColor);
    }

    clearCharHolder();

    let model = null;
    try {
      if (typeof charFactory === 'function') {
        const res = charFactory(THREE);
        if (res && res.isObject3D) {
          model = res;
        } else if (res && typeof res === 'object') {
          model = res.group || res.mesh || res.root || null;
          if (typeof res.animate === 'function') charAnimFn = res.animate;
          else if (typeof res.update === 'function') charAnimFn = res.update;
        }
      } else if (charFactory && charFactory.isObject3D) {
        model = charFactory;
      }
    } catch (err) {
      console.warn('[playable-controller] charFactory failed, using fallback avatar:', err);
    }

    if (!model) {
      model = buildFallbackCharacter(accentColor);
    }

    // Ground the character cleanly at y = 0 and ensure readable scale
    model.updateMatrixWorld(true);
    const box = new THREE.Box3().setFromObject(model);
    if (!box.isEmpty()) {
      const size = new THREE.Vector3();
      box.getSize(size);
      let scale = 1;
      if (size.y > 0.01 && (size.y < 0.9 || size.y > 3.6)) {
        scale = 2.15 / size.y;
        model.scale.multiplyScalar(scale);
        model.updateMatrixWorld(true);
        box.setFromObject(model);
      }
      model.position.y -= box.min.y;
    }

    model.traverse((obj) => {
      if (obj.isMesh) {
        obj.castShadow = true;
        obj.receiveShadow = true;
      }
    });

    charHolder.add(model);
  }

  // Initialize with default fallback survivor
  setCharacter(null, accentColor);
  scene.add(playerRoot);

  // ---------------------------------------------------------
  // 5. NAVIGATION, COLLISION & HEIGHT SAMPLING
  // ---------------------------------------------------------
  function isInBridgeCorridor(x, z) {
    return Math.abs(z) <= BRIDGE_HALF_W || Math.abs(x) <= BRIDGE_HALF_W;
  }

  function sampleTerrainY(x, z) {
    return typeof terrainHeight === 'function' ? terrainHeight(x, z) : 0;
  }

  function computePlayerY(x, z) {
    const groundY = sampleTerrainY(x, z);
    const r = Math.hypot(x, z);
    if (isInBridgeCorridor(x, z)) {
      if (r >= MOAT_INNER_R && r <= MOAT_OUTER_R) {
        return BRIDGE_DECK_Y;
      }
      // Smooth short ramp at bridge approaches so stepping onto/off deck never pops
      if (r >= MOAT_INNER_R - 1.0 && r < MOAT_INNER_R) {
        const blend = (r - (MOAT_INNER_R - 1.0)) / 1.0;
        return groundY + (BRIDGE_DECK_Y - groundY) * blend;
      }
      if (r > MOAT_OUTER_R && r <= MOAT_OUTER_R + 1.0) {
        const blend = 1.0 - (r - MOAT_OUTER_R) / 1.0;
        return groundY + (BRIDGE_DECK_Y - groundY) * blend;
      }
    }
    return groundY;
  }

  function detectZone(x, z) {
    const r = Math.hypot(x, z);
    if (r < 19.25) return 'loop';
    if (Math.abs(x) >= Math.abs(z)) {
      return x < 0 ? 'forest' : 'wasteland';
    }
    return z < 0 ? 'snow' : 'desert';
  }

  function resolvePosition(prevX, prevZ, candX, candZ) {
    let nx = candX;
    let nz = candZ;

    // 1. Keep cleanly inside 58-unit island radius
    let nr = Math.hypot(nx, nz);
    if (nr > ISLAND_MAX_R) {
      const s = ISLAND_MAX_R / nr;
      nx *= s;
      nz *= s;
      nr = ISLAND_MAX_R;
    }

    // 2. River moat & 4-bridge collision with smooth bank / guardrail sliding
    if (nr > MOAT_INNER_R && nr < MOAT_OUTER_R) {
      if (!isInBridgeCorridor(nx, nz)) {
        const prevR = Math.hypot(prevX, prevZ);
        if (prevR > MOAT_INNER_R && prevR < MOAT_OUTER_R && isInBridgeCorridor(prevX, prevZ)) {
          // Player is on a bridge: clamp sideways motion to the bridge guardrail
          if (Math.abs(prevX) >= Math.abs(prevZ)) {
            nz = Math.max(-BRIDGE_HALF_W, Math.min(BRIDGE_HALF_W, nz));
          } else {
            nx = Math.max(-BRIDGE_HALF_W, Math.min(BRIDGE_HALF_W, nx));
          }
        } else if (prevR <= MOAT_INNER_R + 0.1) {
          // Slide smoothly along the inner Loop river bank
          const s = MOAT_INNER_R / nr;
          nx *= s;
          nz *= s;
        } else if (prevR >= MOAT_OUTER_R - 0.1) {
          // Slide smoothly along the outer biome river bank
          const s = MOAT_OUTER_R / nr;
          nx *= s;
          nz *= s;
        } else {
          // Fallback push to nearest bank
          const targetR = Math.abs(nr - MOAT_INNER_R) < Math.abs(nr - MOAT_OUTER_R)
            ? MOAT_INNER_R
            : MOAT_OUTER_R;
          const s = targetR / nr;
          nx *= s;
          nz *= s;
        }
      }
    }

    return { x: nx, z: nz };
  }

  function movePlayerBy(dx, dz) {
    const dist = Math.hypot(dx, dz);
    if (dist < 1e-6) return;
    // Substep fast motion (e.g. dash) so the player can never tunnel past the moat
    const steps = Math.max(1, Math.ceil(dist / 0.55));
    const sx = dx / steps;
    const sz = dz / steps;
    for (let i = 0; i < steps; i++) {
      const next = resolvePosition(player.x, player.z, player.x + sx, player.z + sz);
      player.x = next.x;
      player.z = next.z;
    }
    player.y = computePlayerY(player.x, player.z);
  }

  // ---------------------------------------------------------
  // 6. WEAPON PICKUPS
  // ---------------------------------------------------------
  function parseRespawnSeconds(sp) {
    if (typeof sp.respawnTime === 'number' && sp.respawnTime > 0) return sp.respawnTime;
    if (typeof sp.timer === 'number' && sp.timer > 0) return sp.timer;
    if (typeof sp.timer === 'string') {
      const m = sp.timer.match(/(\d+(?:\.\d+)?)/);
      if (m) return Math.max(5, parseFloat(m[1]));
    }
    return 45;
  }

  function getSpawnCoords(sp) {
    if (Array.isArray(sp.pos)) {
      return { x: sp.pos[0], y: sp.pos[1] || 0, z: sp.pos[2] };
    }
    if (sp.pos && typeof sp.pos.x === 'number') {
      return { x: sp.pos.x, y: sp.pos.y || 0, z: sp.pos.z };
    }
    if (typeof sp.x === 'number' && typeof sp.z === 'number') {
      return { x: sp.x, y: sp.y || 0, z: sp.z };
    }
    return null;
  }

  function updateSpawnPickups(dt, interactRadius = PICKUP_RADIUS) {
    if (!Array.isArray(spawnPoints) || spawnPoints.length === 0) return;

    for (let i = 0; i < spawnPoints.length; i++) {
      const sp = spawnPoints[i];
      if (!sp) continue;
      const key = sp.id != null ? sp.id : i;

      let remaining = respawnTimers.get(key) || 0;
      if (remaining > 0) {
        remaining = Math.max(0, remaining - dt);
        respawnTimers.set(key, remaining);
        sp.ready = remaining <= 0;
        sp.cooldown = remaining;
      } else if (sp.ready === undefined) {
        sp.ready = true;
      }

      if (!enabled || remaining > 0 || sp.ready === false) continue;

      const coords = getSpawnCoords(sp);
      if (!coords) continue;

      const dist = Math.hypot(player.x - coords.x, player.z - coords.z);
      if (dist <= interactRadius) {
        const weaponName = sp.weapon || sp.name || sp.id || 'Weapon';
        const color = sp.tierColor || sp.color || accentColor;
        const sy = sampleTerrainY(coords.x, coords.z);

        equippedWeapon = weaponName;
        const respawnSec = parseRespawnSeconds(sp);
        respawnTimers.set(key, respawnSec);
        sp.ready = false;
        sp.cooldown = respawnSec;

        pulseFlash = 1.0;
        emitBurst(coords.x, sy + 1.2, coords.z, color, 28);
        emitRunePulse(coords.x, sy + 0.15, coords.z, color, 3.2);
      }
    }
  }

  // ---------------------------------------------------------
  // 7. ABILITIES: KINETIC DASH & MAGICKA 2 PULSE
  // ---------------------------------------------------------
  function triggerDash() {
    if (!enabled || dashCooldown > 0 || dashTimer > 0) return;

    const inputVec = computeInputVector();
    if (inputVec.lengthSq() > 0.001) {
      dashDir.copy(inputVec).normalize();
      player.yaw = Math.atan2(dashDir.x, dashDir.z);
    } else {
      dashDir.set(Math.sin(player.yaw), 0, Math.cos(player.yaw)).normalize();
    }

    dashTimer = DASH_DURATION;
    dashCooldown = DASH_COOLDOWN;
    dashTrailAccum = 0;
    pulseFlash = 0.8;

    emitRunePulse(player.x, player.y + 0.15, player.z, accentColor, 3.4);
    emitDashTrail(player.x, player.y + 0.9, player.z, accentColor);
  }

  function triggerAbilityPulse(aimX, aimZ) {
    if (!enabled || pulseCooldown > 0) return;

    if (typeof aimX === 'number' && typeof aimZ === 'number') {
      const dx = aimX - player.x;
      const dz = aimZ - player.z;
      if (dx * dx + dz * dz > 0.04) {
        player.yaw = Math.atan2(dx, dz);
      }
    }

    pulseCooldown = PULSE_COOLDOWN;
    pulseFlash = 1.0;

    emitRunePulse(player.x, player.y + 0.15, player.z, accentColor, 4.8);
    emitBurst(player.x, player.y + 1.05, player.z, accentColor, 26);

    // Allow E / ability pulse to also snag a nearby ready weapon slightly further out
    updateSpawnPickups(0, PICKUP_RADIUS + 1.2);
  }

  // ---------------------------------------------------------
  // 8. INPUT HANDLING (WASD, ARROWS, SPACE, E, CANVAS CLICK)
  // ---------------------------------------------------------
  function isEditableTarget(target) {
    if (!target) return false;
    const tag = target.tagName;
    return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || target.isContentEditable;
  }

  function computeInputVector() {
    let forward = 0;
    let right = 0;
    if (keys['KeyW'] || keys['ArrowUp']) forward += 1;
    if (keys['KeyS'] || keys['ArrowDown']) forward -= 1;
    if (keys['KeyD'] || keys['ArrowRight']) right += 1;
    if (keys['KeyA'] || keys['ArrowLeft']) right -= 1;

    moveDir.set(0, 0, 0);
    if (forward === 0 && right === 0) return moveDir;

    // Align movement to the active isometric camera's horizontal basis
    camera.getWorldDirection(camForward);
    camForward.y = 0;
    if (camForward.lengthSq() < 1e-4) {
      camForward.set(-1, 0, -1).normalize();
    } else {
      camForward.normalize();
    }
    camRight.crossVectors(camForward, WORLD_UP).normalize();

    moveDir
      .addScaledVector(camForward, forward)
      .addScaledVector(camRight, right);
    if (moveDir.lengthSq() > 1e-4) {
      moveDir.normalize();
    }
    return moveDir;
  }

  function onKeyDown(e) {
    if (!enabled || isEditableTarget(e.target)) return;

    const code = e.code;
    if (
      code === 'KeyW' || code === 'KeyA' || code === 'KeyS' || code === 'KeyD' ||
      code === 'ArrowUp' || code === 'ArrowDown' || code === 'ArrowLeft' || code === 'ArrowRight'
    ) {
      keys[code] = true;
      if (code.startsWith('Arrow')) {
        e.preventDefault();
        e.stopImmediatePropagation();
      }
      return;
    }

    if (code === 'Space') {
      e.preventDefault();
      if (!e.repeat) triggerDash();
      return;
    }

    if (code === 'KeyE') {
      e.preventDefault();
      if (!e.repeat) triggerAbilityPulse();
    }
  }

  function onKeyUp(e) {
    keys[e.code] = false;
  }

  function onBlur() {
    for (const k in keys) keys[k] = false;
  }

  function onPointerDown(e) {
    if (!enabled || e.button !== 0) return;
    if (!e.target || e.target.tagName !== 'CANVAS') return;

    const rect = e.target.getBoundingClientRect();
    ndc.x = ((e.clientX - rect.left) / rect.width) * 2 - 1;
    ndc.y = -((e.clientY - rect.top) / rect.height) * 2 + 1;

    groundPlane.constant = -player.y;
    raycaster.setFromCamera(ndc, camera);
    if (raycaster.ray.intersectPlane(groundPlane, rayHit)) {
      triggerAbilityPulse(rayHit.x, rayHit.z);
    } else {
      triggerAbilityPulse();
    }
  }

  // Capture phase so Arrow keys drive movement instead of storyboard while Play Mode is active
  window.addEventListener('keydown', onKeyDown, true);
  window.addEventListener('keyup', onKeyUp, true);
  window.addEventListener('blur', onBlur);
  window.addEventListener('pointerdown', onPointerDown);

  // ---------------------------------------------------------
  // 9. PUBLIC API
  // ---------------------------------------------------------
  function syncPlayerTransform() {
    playerRoot.position.set(player.x, player.y, player.z);
    charHolder.rotation.y = player.yaw;
  }

  function snapCameraToPlayer() {
    camLookTarget.set(player.x, player.y + 1.2, player.z);
    camera.position.set(
      player.x + CAM_OFFSET.x,
      player.y + CAM_OFFSET.y,
      player.z + CAM_OFFSET.z
    );
    camera.lookAt(camLookTarget);
    if (controls && controls.target) {
      controls.target.copy(camLookTarget);
    }
  }

  function teleportToZone(zoneId) {
    const target = ZONE_SPAWNS[zoneId] || ZONE_SPAWNS.loop;
    player.x = target.x;
    player.z = target.z;
    player.y = computePlayerY(player.x, player.z);
    dashTimer = 0;

    syncPlayerTransform();
    if (enabled) {
      snapCameraToPlayer();
    }

    pulseFlash = 1.0;
    emitRunePulse(player.x, player.y + 0.15, player.z, accentColor, 4.2);
    emitBurst(player.x, player.y + 1.0, player.z, accentColor, 20);
  }

  function setEnabled(bool) {
    const next = Boolean(bool);
    if (next === enabled) return;
    enabled = next;

    playerRoot.visible = enabled;

    if (enabled) {
      player.y = computePlayerY(player.x, player.z);
      syncPlayerTransform();
      if (controls) {
        controls.enabled = false;
      }
      camLookTarget.set(player.x, player.y + 1.2, player.z);
      emitRunePulse(player.x, player.y + 0.15, player.z, accentColor, 3.8);
    } else {
      for (const k in keys) keys[k] = false;
      dashTimer = 0;
      if (controls) {
        if (controls.target) {
          controls.target.set(player.x, player.y + 1.2, player.z);
        }
        controls.enabled = true;
        if (typeof controls.update === 'function') {
          controls.update();
        }
      }
    }
  }

  function isEnabled() {
    return enabled;
  }

  function getState() {
    return {
      x: player.x,
      z: player.z,
      zone: detectZone(player.x, player.z),
      weapon: equippedWeapon,
      dashReady: dashCooldown <= 0,
      enabled
    };
  }

  // ---------------------------------------------------------
  // 10. FRAME UPDATE
  // ---------------------------------------------------------
  function update(dt, t) {
    const stepDt = Math.min(Math.max(dt || 0, 0), 0.05);
    const time = typeof t === 'number' ? t : performance.now() * 0.001;

    // Cooldowns always tick down smoothly
    if (dashCooldown > 0) dashCooldown = Math.max(0, dashCooldown - stepDt);
    if (pulseCooldown > 0) pulseCooldown = Math.max(0, pulseCooldown - stepDt);
    if (pulseFlash > 0) pulseFlash = Math.max(0, pulseFlash - stepDt * 2.8);

    // Respawn timers tick even if Play Mode is paused
    updateSpawnPickups(stepDt);

    if (!enabled) return;

    // Movement & Kinetic Dash
    let isMoving = false;
    if (dashTimer > 0) {
      dashTimer = Math.max(0, dashTimer - stepDt);
      movePlayerBy(dashDir.x * DASH_SPEED * stepDt, dashDir.z * DASH_SPEED * stepDt);
      player.speed = DASH_SPEED;
      isMoving = true;

      dashTrailAccum += stepDt;
      if (dashTrailAccum >= DASH_TRAIL_INTERVAL) {
        dashTrailAccum = 0;
        emitDashTrail(player.x, player.y + 0.9, player.z, accentColor);
      }
    } else {
      const inputVec = computeInputVector();
      if (inputVec.lengthSq() > 0.001) {
        movePlayerBy(inputVec.x * MOVE_SPEED * stepDt, inputVec.z * MOVE_SPEED * stepDt);
        const targetYaw = Math.atan2(inputVec.x, inputVec.z);
        // Smooth shortest-arc yaw turn
        let diff = targetYaw - player.yaw;
        while (diff > Math.PI) diff -= Math.PI * 2;
        while (diff < -Math.PI) diff += Math.PI * 2;
        player.yaw += diff * Math.min(1, stepDt * 14);
        player.speed = MOVE_SPEED;
        isMoving = true;
      } else {
        player.speed = 0;
      }
    }

    // Ensure Y stays clamped to terrainHeight or bridge deck (1.45)
    player.y = computePlayerY(player.x, player.z);
    syncPlayerTransform();

    // Subtle walk bob, dash lean, and optional character factory animation
    if (isMoving) {
      walkCycle += stepDt * (dashTimer > 0 ? 18 : 11);
      charHolder.position.y = Math.abs(Math.sin(walkCycle)) * (dashTimer > 0 ? 0.2 : 0.14);
      charHolder.rotation.x = dashTimer > 0 ? 0.24 : 0.06;
    } else {
      charHolder.position.y = Math.sin(time * 2.4) * 0.03;
      charHolder.rotation.x *= Math.max(0, 1 - stepDt * 10);
    }

    if (charAnimFn) {
      try {
        charAnimFn(stepDt, time, isMoving, player.speed / MOVE_SPEED);
      } catch (_) {}
    }

    // Ground rune ring & light feedback
    const dashReady = dashCooldown <= 0;
    const baseScale = (dashReady ? 1.0 : 0.86) + Math.sin(time * 3.5) * 0.04 + pulseFlash * 0.45;
    ringMesh.scale.set(baseScale, baseScale, 1);
    ringMesh.rotation.z = time * (dashTimer > 0 ? 4.0 : 0.9);
    ringMat.opacity = (dashReady ? 0.72 : 0.34) + pulseFlash * 0.28;

    innerRingMesh.rotation.z = -time * 1.4;
    innerRingMat.opacity = 0.28 + pulseFlash * 0.45;
    playerLight.intensity = 6 + pulseFlash * 10 + (dashTimer > 0 ? 6 : 0);

    // Smooth isometric follow camera (+18, +22, +18)
    desiredCamPos.set(
      player.x + CAM_OFFSET.x,
      player.y + CAM_OFFSET.y,
      player.z + CAM_OFFSET.z
    );
    desiredLookTarget.set(player.x, player.y + 1.2, player.z);

    const smooth = 1 - Math.exp(-7.5 * stepDt);
    camera.position.lerp(desiredCamPos, smooth);
    camLookTarget.lerp(desiredLookTarget, smooth);
    camera.lookAt(camLookTarget);
    if (controls && controls.target) {
      controls.target.copy(camLookTarget);
    }
  }

  // Place player cleanly on initial spawn height
  player.y = computePlayerY(player.x, player.z);
  syncPlayerTransform();

  return {
    setEnabled,
    isEnabled,
    setCharacter,
    teleportToZone,
    getState,
    update
  };
}
