// Survival of the Damned — Active PvE Biome Mobs + Unmistakable Red Human Player Aura
// Zero external imports. Receives (THREE, scene, terrainHeight, vfxEngine, audioEngine).

export function createPveCombatSystem(
  THREE,
  scene,
  terrainHeight,
  vfxEngine = null,
  audioEngine = null,
  options = null
) {
  const sampleY = typeof terrainHeight === 'function' ? terrainHeight : () => 0.9;

  // ---------------------------------------------------------------------------
  // CONSTANTS
  // ---------------------------------------------------------------------------
  const SAFE_ZONE_RADIUS = 22.6; // Strictly outside Chicago Loop + Moat (r > 22.5)
  const ISLAND_MAX_RADIUS = 53.5;
  const AGGRO_RANGE = 16.0;
  const LEASH_RANGE = 24.0;
  const RESPAWN_SECONDS = 12.5;
  const HIT_FLASH_DURATION = 0.22;
  const KNOCKBACK_DAMPING = 7.5;
  const GRAVITY = 26.0;
  const DEATH_COLLAPSE_DURATION = 0.72;
  const RESPAWN_FADE_DURATION = 0.85;
  const AGGRO_ANTICIPATION_DURATION = 0.42;
  const LUNGE_WINDUP_DURATION = 0.16;
  const LUNGE_ACTIVE_DURATION = 0.28;
  const LUNGE_RECOVER_DURATION = 0.14;
  const LUNGE_TOTAL_DURATION =
    LUNGE_WINDUP_DURATION + LUNGE_ACTIVE_DURATION + LUNGE_RECOVER_DURATION;

  // Ranged/tactical mob grenade throw parameters
  const MOB_THROW_MIN_RANGE = 10.0;
  const MOB_THROW_MAX_RANGE = 26.0;
  const MOB_THROW_COOLDOWN_MIN = 8.0;
  const MOB_THROW_COOLDOWN_MAX = 14.0;
  const MOB_THROW_WINDUP_DURATION = 0.55;
  const GLOBAL_MOB_THROW_SPACING = 1.2;

  function clamp(v, lo, hi) {
    return v < lo ? lo : v > hi ? hi : v;
  }

  function computeAoEFalloff(dist, radius) {
    if (!(radius > 0) || !Number.isFinite(dist)) return 0;
    const d = Math.max(0, dist);
    return d >= radius ? 0 : (Math.pow(1 - d / radius, 1.35) * 0.85 + 0.15);
  }

  function smoothstep(edge0, edge1, x) {
    const t = clamp((x - edge0) / (edge1 - edge0), 0, 1);
    return t * t * (3 - 2 * t);
  }

  function shortestAngleDiff(from, to) {
    let diff = (to - from) % (Math.PI * 2);
    if (diff > Math.PI) diff -= Math.PI * 2;
    if (diff < -Math.PI) diff += Math.PI * 2;
    return diff;
  }

  // ---------------------------------------------------------------------------
  // ROOT GROUP & STATE
  // ---------------------------------------------------------------------------
  const rootGroup = new THREE.Group();
  rootGroup.name = 'pve-combat-system';
  if (scene && typeof scene.add === 'function') {
    scene.add(rootGroup);
  }

  const mobs = [];
  const attachedAuras = [];
  let totalKills = 0;
  let totalEnemyThrows = 0;
  let nearestMobDist = Infinity;
  let globalThrowSpacingTimer = 0;

  let linkedThrowables = null;
  let onMobThrowCallback = null;

  function parseThrowHook(input) {
    if (!input) return { onMobThrow: null, throwablesSystem: null };
    if (typeof input === 'function') {
      return { onMobThrow: input, throwablesSystem: null };
    }
    if (typeof input === 'object') {
      if (typeof input.throwEnemyGrenade === 'function') {
        return { onMobThrow: null, throwablesSystem: input };
      }
      return {
        onMobThrow: typeof input.onMobThrow === 'function' ? input.onMobThrow : null,
        throwablesSystem:
          input.throwablesSystem && typeof input.throwablesSystem.throwEnemyGrenade === 'function'
            ? input.throwablesSystem
            : null
      };
    }
    return { onMobThrow: null, throwablesSystem: null };
  }

  function setThrowablesSystem(sys) {
    linkedThrowables =
      sys && typeof sys.throwEnemyGrenade === 'function' ? sys : null;
  }

  function setOnMobThrow(cb) {
    onMobThrowCallback = typeof cb === 'function' ? cb : null;
  }

  if (options) {
    const parsed = parseThrowHook(options);
    if (parsed.throwablesSystem) linkedThrowables = parsed.throwablesSystem;
    if (parsed.onMobThrow) onMobThrowCallback = parsed.onMobThrow;
  }

  // Reusable scratch vectors to avoid per-frame allocations
  const _tmpPos = new THREE.Vector3();

  // ---------------------------------------------------------------------------
  // SAFE HELPERS (VFX, AUDIO, COORDS)
  // ---------------------------------------------------------------------------
  function readXZ(input, out) {
    if (!input) return false;
    if (Array.isArray(input)) {
      out.set(Number(input[0]) || 0, Number(input[1]) || 0, Number(input[2]) || 0);
      return true;
    }
    if (typeof input.x === 'number' && typeof input.z === 'number') {
      out.set(input.x, typeof input.y === 'number' ? input.y : 0, input.z);
      return true;
    }
    return false;
  }

  function emitBurst(x, y, z, color, count = 20) {
    if (!vfxEngine || typeof vfxEngine.spawnBurst !== 'function') return;
    try {
      vfxEngine.spawnBurst(new THREE.Vector3(x, y, z), color, count);
    } catch (_) {}
  }

  function emitRunePulse(x, y, z, color, radius = 2.6) {
    if (!vfxEngine || typeof vfxEngine.spawnRunePulse !== 'function') return;
    try {
      vfxEngine.spawnRunePulse(new THREE.Vector3(x, y, z), color, radius);
    } catch (_) {}
  }

  function playSfx(kind, intensity = 1.0) {
    if (!audioEngine) return;
    const methodLists = {
      hit: ['playMobHit', 'playHit', 'playImpact'],
      death: ['playMobDeath', 'playKill', 'playExplosion', 'playImpact'],
      pulse: ['playPulse', 'playAbility', 'playHit']
    };
    const candidates = methodLists[kind] || [];
    for (let i = 0; i < candidates.length; i++) {
      const fn = audioEngine[candidates[i]];
      if (typeof fn === 'function') {
        try {
          fn.call(audioEngine, intensity);
        } catch (_) {}
        return;
      }
    }
  }

  function flatMat(color, opts = {}) {
    return new THREE.MeshStandardMaterial({
      color,
      roughness: opts.roughness !== undefined ? opts.roughness : 0.8,
      metalness: opts.metalness !== undefined ? opts.metalness : 0.08,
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

  function collectFlashMaterials(group) {
    const seen = new Set();
    const list = [];
    group.traverse((child) => {
      if (child.isMesh && child.material && child.material.emissive) {
        if (!seen.has(child.material)) {
          seen.add(child.material);
          list.push({
            mat: child.material,
            baseEmissive: child.material.emissive.clone(),
            baseEmissiveIntensity: child.material.emissiveIntensity || 0
          });
        }
      }
    });
    return list;
  }

  function collectFadeMaterials(group) {
    const seen = new Set();
    const list = [];
    group.traverse((child) => {
      if (child.isMesh && child.material && !seen.has(child.material)) {
        seen.add(child.material);
        list.push({
          mat: child.material,
          baseTransparent: Boolean(child.material.transparent),
          baseOpacity: child.material.opacity !== undefined ? child.material.opacity : 1.0
        });
      }
    });
    return list;
  }

  function setMobOpacity(mob, alpha) {
    const a = clamp(alpha, 0, 1);
    if (Math.abs(mob.lastOpacity - a) < 0.002) return;
    mob.lastOpacity = a;
    const needsTransparent = a < 0.995;
    for (let m = 0; m < mob.fadeMaterials.length; m++) {
      const entry = mob.fadeMaterials[m];
      const mat = entry.mat;
      const targetTransparent = needsTransparent ? true : entry.baseTransparent;
      if (mat.transparent !== targetTransparent) {
        mat.transparent = targetTransparent;
        mat.needsUpdate = true;
      }
      mat.opacity = entry.baseOpacity * a;
    }
  }

  function stepMobSprings(mob, dt) {
    const steps = dt > 0.033 ? 2 : 1;
    const h = dt / steps;
    const kTilt = 140.0;
    const cTilt = 13.5;
    const kSquash = 185.0;
    const cSquash = 15.0;
    for (let s = 0; s < steps; s++) {
      const accP = -kTilt * mob.recoilPitch - cTilt * mob.recoilPitchVel;
      mob.recoilPitchVel += accP * h;
      mob.recoilPitch += mob.recoilPitchVel * h;

      const accR = -kTilt * mob.recoilRoll - cTilt * mob.recoilRollVel;
      mob.recoilRollVel += accR * h;
      mob.recoilRoll += mob.recoilRollVel * h;

      const accS = -kSquash * mob.squash - cSquash * mob.squashVel;
      mob.squashVel += accS * h;
      mob.squash += mob.squashVel * h;
    }
    mob.recoilPitch = clamp(mob.recoilPitch, -0.85, 0.85);
    mob.recoilRoll = clamp(mob.recoilRoll, -0.85, 0.85);
    mob.squash = clamp(mob.squash, -0.42, 0.42);
  }

  function enforceSafeBounds(mob) {
    const r = Math.hypot(mob.x, mob.z);
    if (r < SAFE_ZONE_RADIUS) {
      if (r < 0.001) {
        const homeR = Math.hypot(mob.homeX, mob.homeZ) || 1;
        mob.x = (mob.homeX / homeR) * SAFE_ZONE_RADIUS;
        mob.z = (mob.homeZ / homeR) * SAFE_ZONE_RADIUS;
      } else {
        const scale = SAFE_ZONE_RADIUS / r;
        mob.x *= scale;
        mob.z *= scale;
      }
      // Remove inward radial velocity so mob doesn't jitter against safe zone wall
      const nx = mob.x / SAFE_ZONE_RADIUS;
      const nz = mob.z / SAFE_ZONE_RADIUS;
      const inward = mob.vx * nx + mob.vz * nz;
      if (inward < 0) {
        mob.vx -= inward * nx;
        mob.vz -= inward * nz;
      }
    } else if (r > ISLAND_MAX_RADIUS) {
      const scale = ISLAND_MAX_RADIUS / r;
      mob.x *= scale;
      mob.z *= scale;
      const nx = mob.x / ISLAND_MAX_RADIUS;
      const nz = mob.z / ISLAND_MAX_RADIUS;
      const outward = mob.vx * nx + mob.vz * nz;
      if (outward > 0) {
        mob.vx -= outward * nx;
        mob.vz -= outward * nz;
      }
    }
  }

  // ---------------------------------------------------------------------------
  // 1. UNMISTAKABLE RED HUMAN PLAYER AURA (#ef4444)
  // ---------------------------------------------------------------------------
  function attachHumanAura(targetGroup) {
    if (!targetGroup || typeof targetGroup.add !== 'function') return null;

    // Remove previous aura on this targetGroup if re-attaching
    for (let i = attachedAuras.length - 1; i >= 0; i--) {
      if (attachedAuras[i].target === targetGroup) {
        targetGroup.remove(attachedAuras[i].group);
        attachedAuras.splice(i, 1);
      }
    }

    const auraGroup = new THREE.Group();
    auraGroup.name = 'HumanPlayerRedAura';

    // A. Pulsing double ground ring (#ef4444 outer + #f87171 inner)
    const outerRingGeo = new THREE.RingGeometry(0.96, 1.18, 40);
    outerRingGeo.rotateX(-Math.PI / 2);
    const outerRingMat = new THREE.MeshBasicMaterial({
      color: 0xef4444,
      transparent: true,
      opacity: 0.92,
      side: THREE.DoubleSide,
      depthWrite: false
    });
    const outerRing = new THREE.Mesh(outerRingGeo, outerRingMat);
    outerRing.position.y = 0.06;
    outerRing.renderOrder = 4;
    auraGroup.add(outerRing);

    const innerRingGeo = new THREE.RingGeometry(0.62, 0.76, 36);
    innerRingGeo.rotateX(-Math.PI / 2);
    const innerRingMat = new THREE.MeshBasicMaterial({
      color: 0xf87171,
      transparent: true,
      opacity: 0.85,
      side: THREE.DoubleSide,
      depthWrite: false
    });
    const innerRing = new THREE.Mesh(innerRingGeo, innerRingMat);
    innerRing.position.y = 0.075;
    innerRing.renderOrder = 4;
    auraGroup.add(innerRing);

    // Subtle soft red ground glow disc beneath the double rings
    const glowDiscGeo = new THREE.CircleGeometry(1.16, 32);
    glowDiscGeo.rotateX(-Math.PI / 2);
    const glowDiscMat = new THREE.MeshBasicMaterial({
      color: 0xef4444,
      transparent: true,
      opacity: 0.16,
      side: THREE.DoubleSide,
      depthWrite: false,
      blending: THREE.AdditiveBlending
    });
    const glowDisc = new THREE.Mesh(glowDiscGeo, glowDiscMat);
    glowDisc.position.y = 0.045;
    auraGroup.add(glowDisc);

    // B. Subtle red vertical rim halo cylinder
    const rimHaloGeo = new THREE.CylinderGeometry(0.84, 0.98, 1.65, 28, 1, true);
    const rimHaloMat = new THREE.MeshBasicMaterial({
      color: 0xef4444,
      transparent: true,
      opacity: 0.15,
      side: THREE.DoubleSide,
      depthWrite: false,
      blending: THREE.AdditiveBlending
    });
    const rimHalo = new THREE.Mesh(rimHaloGeo, rimHaloMat);
    rimHalo.position.y = 0.88;
    auraGroup.add(rimHalo);

    // Crisp red vertical rim edge ring at mid-torso
    const waistRimGeo = new THREE.TorusGeometry(0.9, 0.022, 8, 32);
    waistRimGeo.rotateX(Math.PI / 2);
    const waistRimMat = new THREE.MeshBasicMaterial({
      color: 0xef4444,
      transparent: true,
      opacity: 0.42,
      depthWrite: false,
      blending: THREE.AdditiveBlending
    });
    const waistRim = new THREE.Mesh(waistRimGeo, waistRimMat);
    waistRim.position.y = 0.95;
    auraGroup.add(waistRim);

    // C. Floating small red diamond chevron above the head
    const markerGroup = new THREE.Group();
    const baseMarkerY = 2.65;
    markerGroup.position.y = baseMarkerY;

    const diamondGeo = new THREE.OctahedronGeometry(0.17, 0);
    diamondGeo.scale(0.85, 1.35, 0.85);
    const diamondMat = new THREE.MeshBasicMaterial({
      color: 0xef4444
    });
    const diamond = new THREE.Mesh(diamondGeo, diamondMat);
    diamond.position.y = 0.16;
    markerGroup.add(diamond);

    // Small downward chevron / pointer beneath the diamond
    const chevronGeo = new THREE.ConeGeometry(0.13, 0.16, 4);
    chevronGeo.rotateX(Math.PI);
    const chevronMat = new THREE.MeshBasicMaterial({
      color: 0xfca5a5
    });
    const chevron = new THREE.Mesh(chevronGeo, chevronMat);
    chevron.position.y = -0.09;
    markerGroup.add(chevron);

    // Tiny halo ring framing the diamond
    const markerHaloGeo = new THREE.RingGeometry(0.21, 0.25, 24);
    markerHaloGeo.rotateX(-Math.PI / 2);
    const markerHaloMat = new THREE.MeshBasicMaterial({
      color: 0xef4444,
      transparent: true,
      opacity: 0.72,
      side: THREE.DoubleSide,
      depthWrite: false
    });
    const markerHalo = new THREE.Mesh(markerHaloGeo, markerHaloMat);
    markerHalo.position.y = 0.16;
    markerGroup.add(markerHalo);

    auraGroup.add(markerGroup);
    targetGroup.add(auraGroup);

    const record = {
      target: targetGroup,
      group: auraGroup,
      outerRing,
      outerRingMat,
      innerRing,
      innerRingMat,
      glowDiscMat,
      rimHalo,
      rimHaloMat,
      waistRim,
      waistRimMat,
      markerGroup,
      diamond,
      chevron,
      baseMarkerY
    };
    attachedAuras.push(record);
    return auraGroup;
  }

  function updateHumanAuras(t) {
    for (let i = attachedAuras.length - 1; i >= 0; i--) {
      const a = attachedAuras[i];
      if (!a.group.parent) {
        attachedAuras.splice(i, 1);
        continue;
      }
      const pulse = 0.5 + 0.5 * Math.sin(t * 4.2);
      const fastPulse = 0.5 + 0.5 * Math.sin(t * 6.0 + 1.1);

      const outerScale = 0.96 + pulse * 0.12;
      a.outerRing.scale.set(outerScale, 1, outerScale);
      a.outerRingMat.opacity = 0.72 + pulse * 0.28;

      const innerScale = 1.04 - pulse * 0.09;
      a.innerRing.scale.set(innerScale, 1, innerScale);
      a.innerRing.rotation.y = -t * 1.1;
      a.innerRingMat.opacity = 0.65 + fastPulse * 0.3;

      a.glowDiscMat.opacity = 0.12 + pulse * 0.1;

      a.rimHaloMat.opacity = 0.1 + pulse * 0.09;
      a.rimHalo.rotation.y = t * 0.45;

      a.waistRim.position.y = 0.75 + pulse * 0.38;
      a.waistRimMat.opacity = 0.28 + (1 - pulse) * 0.25;

      a.markerGroup.position.y = a.baseMarkerY + Math.sin(t * 3.8) * 0.12;
      a.diamond.rotation.y = t * 2.4;
      a.chevron.rotation.y = -t * 2.4;
    }
  }

  // ---------------------------------------------------------------------------
  // 2. FLOATING WORLD-SPACE HP BAR (ALWAYS-FACING SPRITE)
  // ---------------------------------------------------------------------------
  function createHpBar(label, barHeight) {
    let canvas = null;
    let ctx = null;
    let texture = null;
    let sprite = null;

    if (typeof document !== 'undefined' && typeof document.createElement === 'function') {
      canvas = document.createElement('canvas');
      canvas.width = 160;
      canvas.height = 38;
      ctx = canvas.getContext('2d');
      texture = new THREE.CanvasTexture(canvas);
      texture.minFilter = THREE.LinearFilter;
      texture.magFilter = THREE.LinearFilter;

      const mat = new THREE.SpriteMaterial({
        map: texture,
        transparent: true,
        depthTest: true,
        depthWrite: false
      });
      sprite = new THREE.Sprite(mat);
      sprite.scale.set(2.15, 0.52, 1);
      sprite.position.y = barHeight;
      sprite.renderOrder = 6;
    } else {
      // Headless fallback plane
      const fallbackMat = new THREE.MeshBasicMaterial({ color: 0x22c55e, side: THREE.DoubleSide });
      sprite = new THREE.Mesh(new THREE.PlaneGeometry(1.6, 0.22), fallbackMat);
      sprite.position.y = barHeight;
    }

    let lastRatio = -1;
    let lastAggro = null;

    function redraw(hp, maxHp, aggro) {
      if (!ctx || !texture) return;
      const ratio = Math.max(0, Math.min(1, maxHp > 0 ? hp / maxHp : 0));
      if (Math.abs(ratio - lastRatio) < 0.005 && aggro === lastAggro) return;
      lastRatio = ratio;
      lastAggro = aggro;

      ctx.clearRect(0, 0, canvas.width, canvas.height);

      // Mob name label
      ctx.font = 'bold 13px system-ui, -apple-system, sans-serif';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillStyle = 'rgba(0, 0, 0, 0.85)';
      ctx.fillText(label, canvas.width / 2 + 1, 11);
      ctx.fillStyle = aggro ? '#fde047' : '#e2e8f0';
      ctx.fillText(label, canvas.width / 2, 10);

      // Bar background frame
      const bx = 14;
      const by = 20;
      const bw = canvas.width - 28;
      const bh = 12;

      ctx.fillStyle = 'rgba(15, 23, 42, 0.88)';
      ctx.fillRect(bx - 2, by - 2, bw + 4, bh + 4);

      // Subtle border (yellow when aggroed, dark slate when patrolling)
      ctx.strokeStyle = aggro ? '#facc15' : '#475569';
      ctx.lineWidth = 1.5;
      ctx.strokeRect(bx - 1.5, by - 1.5, bw + 3, bh + 3);

      // Health fill color: green -> amber -> orange (keeping pure red for human aura)
      let fillColor = '#22c55e';
      if (ratio < 0.35) fillColor = '#f97316';
      else if (ratio < 0.65) fillColor = '#eab308';

      const fillW = Math.max(0, Math.round(bw * ratio));
      if (fillW > 0) {
        ctx.fillStyle = fillColor;
        ctx.fillRect(bx, by, fillW, bh);

        // Top highlight strip
        ctx.fillStyle = 'rgba(255, 255, 255, 0.25)';
        ctx.fillRect(bx, by, fillW, 3);
      }

      texture.needsUpdate = true;
    }

    redraw(1, 1, false);
    return { sprite, redraw };
  }

  // ---------------------------------------------------------------------------
  // 3. DISTINCT LOW-POLY 3D MOB MESH BUILDERS (8 SPECIES)
  // ---------------------------------------------------------------------------
  function buildRaptorMesh() {
    const g = new THREE.Group();
    const rig = new THREE.Group();
    g.add(rig);

    const bodyMat = flatMat(0x1e6b43);
    const bellyMat = flatMat(0xc99c49);
    const stripeMat = flatMat(0x123d28);
    const clawMat = flatMat(0x1d1b18, { roughness: 0.5 });
    const eyeMat = flatMat(0xffc83d, { emissive: 0xffa000, emissiveIntensity: 1.6, roughness: 0.2 });

    // Torso
    const torso = makeMesh(new THREE.BoxGeometry(0.62, 0.58, 1.15), bodyMat);
    torso.position.set(0, 1.05, 0);
    torso.rotation.x = -0.18;
    rig.add(torso);

    const belly = makeMesh(new THREE.BoxGeometry(0.48, 0.22, 0.92), bellyMat);
    belly.position.set(0, 0.82, 0.05);
    rig.add(belly);

    // Dorsal ridge spikes
    for (let i = 0; i < 4; i++) {
      const spike = makeMesh(new THREE.ConeGeometry(0.08, 0.22, 4), stripeMat);
      spike.position.set(0, 1.38 - i * 0.04, 0.3 - i * 0.28);
      rig.add(spike);
    }

    // Neck + Head
    const headPivot = new THREE.Group();
    headPivot.position.set(0, 1.25, 0.55);
    const neck = makeMesh(new THREE.BoxGeometry(0.32, 0.45, 0.34), bodyMat);
    neck.position.set(0, 0.2, 0.14);
    neck.rotation.x = 0.35;
    headPivot.add(neck);

    const skull = makeMesh(new THREE.BoxGeometry(0.38, 0.3, 0.68), bodyMat);
    skull.position.set(0, 0.42, 0.46);
    headPivot.add(skull);

    const jaw = makeMesh(new THREE.BoxGeometry(0.3, 0.12, 0.56), bellyMat);
    jaw.position.set(0, 0.24, 0.44);
    headPivot.add(jaw);

    const eyeL = makeMesh(new THREE.BoxGeometry(0.07, 0.07, 0.07), eyeMat, false, false);
    eyeL.position.set(0.19, 0.48, 0.55);
    const eyeR = eyeL.clone();
    eyeR.position.x = -0.19;
    headPivot.add(eyeL, eyeR);
    rig.add(headPivot);

    // Tail
    const tailPivot = new THREE.Group();
    tailPivot.position.set(0, 1.05, -0.58);
    const tail1 = makeMesh(new THREE.ConeGeometry(0.22, 1.35, 5), bodyMat);
    tail1.rotation.x = -Math.PI / 2 - 0.1;
    tail1.position.set(0, 0.05, -0.68);
    tailPivot.add(tail1);
    rig.add(tailPivot);

    // Legs
    const legL = new THREE.Group();
    legL.position.set(0.28, 0.95, -0.05);
    const thighL = makeMesh(new THREE.BoxGeometry(0.22, 0.56, 0.3), bodyMat);
    thighL.position.set(0, -0.24, 0);
    const shinL = makeMesh(new THREE.BoxGeometry(0.15, 0.52, 0.18), stripeMat);
    shinL.position.set(0, -0.65, -0.06);
    const footL = makeMesh(new THREE.BoxGeometry(0.24, 0.1, 0.38), clawMat);
    footL.position.set(0, -0.9, 0.08);
    legL.add(thighL, shinL, footL);

    const legR = legL.clone();
    legR.position.x = -0.28;
    rig.add(legL, legR);

    // Forearms
    const armL = makeMesh(new THREE.BoxGeometry(0.12, 0.32, 0.14), clawMat);
    armL.position.set(0.32, 0.92, 0.44);
    armL.rotation.x = 0.6;
    const armR = armL.clone();
    armR.position.x = -0.32;
    rig.add(armL, armR);

    return {
      root: g,
      rig,
      barHeight: 2.35,
      animate(phase, speedRatio, lungeAmount = 0) {
        const amp = 0.12 + speedRatio * 0.68;
        const lunge = clamp(lungeAmount, -1, 1);
        legL.rotation.x = Math.sin(phase) * amp - lunge * 0.25;
        legR.rotation.x = -Math.sin(phase) * amp - lunge * 0.25;
        tailPivot.rotation.y = Math.sin(phase * 0.8) * (0.14 + speedRatio * 0.22);
        tailPivot.rotation.x = -lunge * 0.24;
        headPivot.rotation.x = Math.sin(phase * 2) * 0.06 * (0.2 + speedRatio) + lunge * 0.26;
        armL.rotation.x = 0.6 - lunge * 0.55;
        armR.rotation.x = 0.6 - lunge * 0.55;
        rig.position.y = 0;
      }
    };
  }

  function buildSabretoothMesh() {
    const g = new THREE.Group();
    const rig = new THREE.Group();
    g.add(rig);

    const furMat = flatMat(0xc88a3b);
    const maneMat = flatMat(0x8c5523);
    const bellyMat = flatMat(0xe8c78a);
    const fangMat = flatMat(0xf8fafc, { roughness: 0.3 });
    const eyeMat = flatMat(0xfbbf24, { emissive: 0xf59e0b, emissiveIntensity: 1.5 });

    const body = makeMesh(new THREE.BoxGeometry(0.76, 0.62, 1.48), furMat);
    body.position.set(0, 0.82, 0);
    rig.add(body);

    const chest = makeMesh(new THREE.BoxGeometry(0.84, 0.68, 0.62), maneMat);
    chest.position.set(0, 0.88, 0.46);
    rig.add(chest);

    const belly = makeMesh(new THREE.BoxGeometry(0.6, 0.2, 1.15), bellyMat);
    belly.position.set(0, 0.54, -0.05);
    rig.add(belly);

    const head = new THREE.Group();
    head.position.set(0, 1.02, 0.9);
    const cranium = makeMesh(new THREE.BoxGeometry(0.62, 0.52, 0.62), furMat);
    head.add(cranium);
    const snout = makeMesh(new THREE.BoxGeometry(0.4, 0.3, 0.34), bellyMat);
    snout.position.set(0, -0.06, 0.38);
    head.add(snout);

    // Iconic curved sabre fangs
    const fangL = makeMesh(new THREE.ConeGeometry(0.055, 0.36, 4), fangMat);
    fangL.rotation.x = Math.PI;
    fangL.position.set(0.13, -0.26, 0.44);
    const fangR = fangL.clone();
    fangR.position.x = -0.13;
    head.add(fangL, fangR);

    const earL = makeMesh(new THREE.ConeGeometry(0.1, 0.18, 4), maneMat);
    earL.position.set(0.24, 0.32, -0.04);
    const earR = earL.clone();
    earR.position.x = -0.24;
    head.add(earL, earR);

    const eyeL = makeMesh(new THREE.BoxGeometry(0.08, 0.07, 0.07), eyeMat, false, false);
    eyeL.position.set(0.2, 0.08, 0.31);
    const eyeR = eyeL.clone();
    eyeR.position.x = -0.2;
    head.add(eyeL, eyeR);
    rig.add(head);

    const tail = makeMesh(new THREE.BoxGeometry(0.14, 0.14, 0.72), maneMat);
    tail.position.set(0, 0.96, -0.96);
    tail.rotation.x = 0.35;
    rig.add(tail);

    const makeLeg = (x, z) => {
      const l = new THREE.Group();
      l.position.set(x, 0.68, z);
      const limb = makeMesh(new THREE.BoxGeometry(0.22, 0.68, 0.24), furMat);
      limb.position.y = -0.34;
      l.add(limb);
      rig.add(l);
      return l;
    };
    const fl = makeLeg(0.32, 0.52);
    const fr = makeLeg(-0.32, 0.52);
    const bl = makeLeg(0.3, -0.52);
    const br = makeLeg(-0.3, -0.52);

    return {
      root: g,
      rig,
      barHeight: 2.1,
      animate(phase, speedRatio, lungeAmount = 0) {
        const amp = 0.1 + speedRatio * 0.66;
        const lunge = clamp(lungeAmount, -1, 1);
        fl.rotation.x = Math.sin(phase) * amp - lunge * 0.52;
        fr.rotation.x = -Math.sin(phase) * amp - lunge * 0.52;
        bl.rotation.x = -Math.sin(phase) * amp + lunge * 0.36;
        br.rotation.x = Math.sin(phase) * amp + lunge * 0.36;
        head.rotation.x = lunge * 0.22;
        tail.rotation.y = Math.sin(phase * 1.1) * (0.16 + speedRatio * 0.24);
        rig.position.y = 0;
      }
    };
  }

  function buildPolarBearMesh() {
    const g = new THREE.Group();
    const rig = new THREE.Group();
    g.add(rig);

    const furMat = flatMat(0xf1f5f9);
    const shadeMat = flatMat(0xdbeafe);
    const darkMat = flatMat(0x0f172a, { roughness: 0.45 });

    const body = makeMesh(new THREE.BoxGeometry(1.12, 0.92, 1.72), furMat);
    body.position.set(0, 1.0, 0);
    rig.add(body);

    const hump = makeMesh(new THREE.BoxGeometry(1.02, 0.34, 0.72), shadeMat);
    hump.position.set(0, 1.48, 0.36);
    rig.add(hump);

    const head = new THREE.Group();
    head.position.set(0, 1.18, 1.04);
    const skull = makeMesh(new THREE.BoxGeometry(0.68, 0.58, 0.68), furMat);
    head.add(skull);
    const snout = makeMesh(new THREE.BoxGeometry(0.38, 0.32, 0.42), shadeMat);
    snout.position.set(0, -0.06, 0.44);
    head.add(snout);
    const nose = makeMesh(new THREE.BoxGeometry(0.18, 0.14, 0.12), darkMat);
    nose.position.set(0, 0.02, 0.66);
    head.add(nose);

    const earL = makeMesh(new THREE.BoxGeometry(0.16, 0.16, 0.12), furMat);
    earL.position.set(0.28, 0.32, -0.1);
    const earR = earL.clone();
    earR.position.x = -0.28;
    head.add(earL, earR);

    const eyeL = makeMesh(new THREE.BoxGeometry(0.08, 0.08, 0.08), darkMat);
    eyeL.position.set(0.22, 0.1, 0.34);
    const eyeR = eyeL.clone();
    eyeR.position.x = -0.22;
    head.add(eyeL, eyeR);
    rig.add(head);

    const tail = makeMesh(new THREE.BoxGeometry(0.24, 0.22, 0.24), shadeMat);
    tail.position.set(0, 1.08, -0.92);
    rig.add(tail);

    const makeLeg = (x, z) => {
      const l = new THREE.Group();
      l.position.set(x, 0.78, z);
      const limb = makeMesh(new THREE.BoxGeometry(0.36, 0.78, 0.38), furMat);
      limb.position.y = -0.39;
      l.add(limb);
      rig.add(l);
      return l;
    };
    const fl = makeLeg(0.42, 0.58);
    const fr = makeLeg(-0.42, 0.58);
    const bl = makeLeg(0.42, -0.58);
    const br = makeLeg(-0.42, -0.58);

    return {
      root: g,
      rig,
      barHeight: 2.35,
      animate(phase, speedRatio, lungeAmount = 0) {
        const amp = 0.08 + speedRatio * 0.5;
        const lunge = clamp(lungeAmount, -1, 1);
        fl.rotation.x = Math.sin(phase) * amp - lunge * 0.45;
        fr.rotation.x = -Math.sin(phase) * amp - lunge * 0.45;
        bl.rotation.x = -Math.sin(phase) * amp + lunge * 0.24;
        br.rotation.x = Math.sin(phase) * amp + lunge * 0.24;
        head.rotation.y = Math.sin(phase * 0.5) * (0.08 + speedRatio * 0.08);
        head.rotation.x = lunge * 0.16;
        rig.rotation.z = Math.sin(phase) * (0.015 + speedRatio * 0.035);
      }
    };
  }

  function buildYetiMesh() {
    const g = new THREE.Group();
    const rig = new THREE.Group();
    g.add(rig);

    const furMat = flatMat(0xe2e8f0);
    const blueFurMat = flatMat(0x93c5fd);
    const skinMat = flatMat(0x475569);
    const eyeMat = flatMat(0xa5f3fc, { emissive: 0x22d3ee, emissiveIntensity: 2.4, roughness: 0.15 });

    const torso = makeMesh(new THREE.BoxGeometry(1.32, 1.24, 0.88), furMat);
    torso.position.set(0, 1.56, 0);
    rig.add(torso);

    const shoulders = makeMesh(new THREE.BoxGeometry(1.56, 0.52, 0.92), blueFurMat);
    shoulders.position.set(0, 2.02, 0.05);
    rig.add(shoulders);

    // Ice crystals on back/shoulders
    const spikeL = makeMesh(new THREE.ConeGeometry(0.14, 0.48, 4), blueFurMat);
    spikeL.position.set(0.55, 2.38, -0.1);
    spikeL.rotation.z = -0.3;
    const spikeR = spikeL.clone();
    spikeR.position.x = -0.55;
    spikeR.rotation.z = 0.3;
    rig.add(spikeL, spikeR);

    const head = makeMesh(new THREE.BoxGeometry(0.62, 0.62, 0.58), skinMat);
    head.position.set(0, 2.32, 0.28);
    rig.add(head);

    const brow = makeMesh(new THREE.BoxGeometry(0.68, 0.2, 0.62), furMat);
    brow.position.set(0, 2.58, 0.28);
    rig.add(brow);

    const eyeL = makeMesh(new THREE.BoxGeometry(0.11, 0.08, 0.08), eyeMat, false, false);
    eyeL.position.set(0.16, 2.36, 0.58);
    const eyeR = eyeL.clone();
    eyeR.position.x = -0.16;
    rig.add(eyeL, eyeR);

    // Massive long arms
    const armL = new THREE.Group();
    armL.position.set(0.86, 2.0, 0.05);
    const armMeshL = makeMesh(new THREE.BoxGeometry(0.38, 1.32, 0.4), furMat);
    armMeshL.position.y = -0.58;
    const fistL = makeMesh(new THREE.BoxGeometry(0.42, 0.34, 0.44), skinMat);
    fistL.position.y = -1.24;
    armL.add(armMeshL, fistL);

    const armR = armL.clone();
    armR.position.x = -0.86;
    rig.add(armL, armR);

    const legL = new THREE.Group();
    legL.position.set(0.38, 0.96, 0);
    const legMeshL = makeMesh(new THREE.BoxGeometry(0.42, 0.96, 0.44), furMat);
    legMeshL.position.y = -0.48;
    legL.add(legMeshL);

    const legR = legL.clone();
    legR.position.x = -0.38;
    rig.add(legL, legR);

    return {
      root: g,
      rig,
      barHeight: 3.15,
      animate(phase, speedRatio, lungeAmount = 0) {
        const amp = 0.1 + speedRatio * 0.56;
        const lunge = clamp(lungeAmount, -1, 1);
        const armSwing = amp + 0.12;
        legL.rotation.x = Math.sin(phase) * amp;
        legR.rotation.x = -Math.sin(phase) * amp;
        armL.rotation.x = -Math.sin(phase) * armSwing - lunge * 0.72;
        armR.rotation.x = Math.sin(phase) * armSwing - lunge * 0.72;
        rig.rotation.z = Math.sin(phase) * (0.015 + speedRatio * 0.045);
      }
    };
  }

  function buildSandNinjaMesh() {
    const g = new THREE.Group();
    const rig = new THREE.Group();
    g.add(rig);

    const clothMat = flatMat(0xd4a96a);
    const darkWrapMat = flatMat(0x2b211a);
    const sashMat = flatMat(0xb45309, { emissive: 0x451a03, emissiveIntensity: 0.25 });
    const eyeMat = flatMat(0xfde68a, { emissive: 0xf59e0b, emissiveIntensity: 2.5, roughness: 0.15 });
    const bladeMat = flatMat(0xe2e8f0, { metalness: 0.72, roughness: 0.22 });

    const torso = makeMesh(new THREE.BoxGeometry(0.62, 0.78, 0.38), darkWrapMat);
    torso.position.set(0, 1.18, 0);
    rig.add(torso);

    const cloak = makeMesh(new THREE.BoxGeometry(0.7, 0.36, 0.44), clothMat);
    cloak.position.set(0, 1.4, 0);
    rig.add(cloak);

    const sash = makeMesh(new THREE.BoxGeometry(0.66, 0.14, 0.42), sashMat);
    sash.position.set(0, 0.86, 0);
    rig.add(sash);

    // Head + desert turban/hood
    const head = makeMesh(new THREE.BoxGeometry(0.44, 0.44, 0.44), darkWrapMat);
    head.position.set(0, 1.8, 0);
    rig.add(head);

    const hood = makeMesh(new THREE.BoxGeometry(0.5, 0.24, 0.5), clothMat);
    hood.position.set(0, 1.98, -0.02);
    rig.add(hood);

    const eyeL = makeMesh(new THREE.BoxGeometry(0.09, 0.05, 0.06), eyeMat, false, false);
    eyeL.position.set(0.11, 1.82, 0.22);
    const eyeR = eyeL.clone();
    eyeR.position.x = -0.11;
    rig.add(eyeL, eyeR);

    // Dual-blade arms
    const armL = new THREE.Group();
    armL.position.set(0.42, 1.42, 0);
    const sleeveL = makeMesh(new THREE.BoxGeometry(0.2, 0.56, 0.22), darkWrapMat);
    sleeveL.position.y = -0.24;
    const bladeL = makeMesh(new THREE.BoxGeometry(0.06, 0.08, 0.78), bladeMat);
    bladeL.position.set(0, -0.46, 0.38);
    armL.add(sleeveL, bladeL);

    const armR = armL.clone();
    armR.position.x = -0.42;
    rig.add(armL, armR);

    const legL = new THREE.Group();
    legL.position.set(0.18, 0.78, 0);
    const legMeshL = makeMesh(new THREE.BoxGeometry(0.22, 0.78, 0.24), clothMat);
    legMeshL.position.y = -0.39;
    legL.add(legMeshL);

    const legR = legL.clone();
    legR.position.x = -0.18;
    rig.add(legL, legR);

    return {
      root: g,
      rig,
      barHeight: 2.55,
      animate(phase, speedRatio, lungeAmount = 0) {
        const amp = 0.14 + speedRatio * 0.78;
        const lunge = clamp(lungeAmount, -1, 1);
        legL.rotation.x = Math.sin(phase) * amp;
        legR.rotation.x = -Math.sin(phase) * amp;
        armL.rotation.x = -0.35 + Math.sin(phase) * (0.14 + speedRatio * 0.32) - lunge * 0.78;
        armR.rotation.x = -0.35 - Math.sin(phase) * (0.14 + speedRatio * 0.32) - lunge * 0.78;
        rig.position.y = 0;
      }
    };
  }

  function buildDuneStalkerMesh() {
    // Menacing desert scorpion / chitin stalker with curved venomous stinger tail
    const g = new THREE.Group();
    const rig = new THREE.Group();
    g.add(rig);

    const shellMat = flatMat(0x7c2d12, { roughness: 0.65, metalness: 0.18 });
    const plateMat = flatMat(0x292524, { roughness: 0.7, metalness: 0.22 });
    const stingerMat = flatMat(0xf59e0b, { emissive: 0xd97706, emissiveIntensity: 2.0, roughness: 0.2 });
    const eyeMat = flatMat(0xfbbf24, { emissive: 0xf59e0b, emissiveIntensity: 2.5 });

    // Carapace body
    const thorax = makeMesh(new THREE.BoxGeometry(1.18, 0.56, 1.56), shellMat);
    thorax.position.set(0, 0.66, 0);
    rig.add(thorax);

    const ridge = makeMesh(new THREE.BoxGeometry(0.84, 0.24, 1.24), plateMat);
    ridge.position.set(0, 1.0, -0.05);
    rig.add(ridge);

    // Eyes
    const eyeL = makeMesh(new THREE.BoxGeometry(0.12, 0.1, 0.1), eyeMat, false, false);
    eyeL.position.set(0.28, 0.76, 0.78);
    const eyeR = eyeL.clone();
    eyeR.position.x = -0.28;
    rig.add(eyeL, eyeR);

    // Twin front pincers
    const pincerL = new THREE.Group();
    pincerL.position.set(0.66, 0.64, 0.68);
    const clawArmL = makeMesh(new THREE.BoxGeometry(0.24, 0.22, 0.76), shellMat);
    clawArmL.position.set(0.08, 0, 0.36);
    const clawTipL = makeMesh(new THREE.BoxGeometry(0.32, 0.24, 0.42), plateMat);
    clawTipL.position.set(-0.04, 0, 0.84);
    pincerL.add(clawArmL, clawTipL);

    const pincerR = new THREE.Group();
    pincerR.position.set(-0.66, 0.64, 0.68);
    const clawArmR = makeMesh(new THREE.BoxGeometry(0.24, 0.22, 0.76), shellMat);
    clawArmR.position.set(-0.08, 0, 0.36);
    const clawTipR = makeMesh(new THREE.BoxGeometry(0.32, 0.24, 0.42), plateMat);
    clawTipR.position.set(0.04, 0, 0.84);
    pincerR.add(clawArmR, clawTipR);
    rig.add(pincerL, pincerR);

    // Segmented curving scorpion tail
    const tailPivot = new THREE.Group();
    tailPivot.position.set(0, 0.82, -0.78);
    const seg1 = makeMesh(new THREE.BoxGeometry(0.36, 0.34, 0.62), plateMat);
    seg1.position.set(0, 0.24, -0.26);
    seg1.rotation.x = 0.65;
    const seg2 = makeMesh(new THREE.BoxGeometry(0.28, 0.28, 0.64), shellMat);
    seg2.position.set(0, 0.76, -0.34);
    seg2.rotation.x = 1.45;
    const seg3 = makeMesh(new THREE.BoxGeometry(0.22, 0.22, 0.54), plateMat);
    seg3.position.set(0, 1.18, -0.02);
    seg3.rotation.x = 2.4;
    const stinger = makeMesh(new THREE.ConeGeometry(0.12, 0.42, 4), stingerMat);
    stinger.position.set(0, 1.2, 0.32);
    stinger.rotation.x = Math.PI * 0.65;
    tailPivot.add(seg1, seg2, seg3, stinger);
    rig.add(tailPivot);

    // 6 Chitin legs
    const legs = [];
    for (let side of [-1, 1]) {
      for (let i = 0; i < 3; i++) {
        const leg = new THREE.Group();
        leg.position.set(side * 0.62, 0.52, 0.38 - i * 0.42);
        const seg = makeMesh(new THREE.BoxGeometry(0.56, 0.16, 0.16), plateMat);
        seg.position.set(side * 0.26, -0.2, 0);
        seg.rotation.z = side * -0.58;
        leg.add(seg);
        rig.add(leg);
        legs.push({ leg, idx: i, side });
      }
    }

    return {
      root: g,
      rig,
      barHeight: 2.55,
      animate(phase, speedRatio, lungeAmount = 0) {
        const amp = 0.08 + speedRatio * 0.5;
        const lunge = clamp(lungeAmount, -1, 1);
        for (let i = 0; i < legs.length; i++) {
          const item = legs[i];
          const offset = (item.idx + (item.side > 0 ? 0 : 1)) * Math.PI * 0.65;
          item.leg.rotation.y = Math.sin(phase * 1.4 + offset) * amp;
        }
        pincerL.rotation.y = Math.sin(phase * 0.9) * (0.1 + speedRatio * 0.16) - lunge * 0.34;
        pincerR.rotation.y = -Math.sin(phase * 0.9) * (0.1 + speedRatio * 0.16) + lunge * 0.34;
        tailPivot.rotation.x = Math.sin(phase * 0.8) * (0.08 + speedRatio * 0.1) + lunge * 0.42;
      }
    };
  }

  function buildZombieMesh() {
    const g = new THREE.Group();
    const rig = new THREE.Group();
    g.add(rig);

    const skinMat = flatMat(0x6e7f68);
    const shirtMat = flatMat(0x4b5563);
    const pantsMat = flatMat(0x374151);
    const eyeMat = flatMat(0xd9f99d, { emissive: 0xa3e635, emissiveIntensity: 1.8 });

    const torso = makeMesh(new THREE.BoxGeometry(0.66, 0.8, 0.38), shirtMat);
    torso.position.set(0, 1.16, 0.04);
    torso.rotation.x = 0.16;
    rig.add(torso);

    const head = makeMesh(new THREE.BoxGeometry(0.46, 0.46, 0.44), skinMat);
    head.position.set(0, 1.76, 0.16);
    head.rotation.z = 0.14;
    rig.add(head);

    const eyeL = makeMesh(new THREE.BoxGeometry(0.08, 0.06, 0.06), eyeMat, false, false);
    eyeL.position.set(0.11, 1.78, 0.38);
    const eyeR = eyeL.clone();
    eyeR.position.x = -0.11;
    rig.add(eyeL, eyeR);

    // Outstretched grasping shambler arms
    const armL = new THREE.Group();
    armL.position.set(0.44, 1.44, 0.1);
    const armMeshL = makeMesh(new THREE.BoxGeometry(0.2, 0.68, 0.2), skinMat);
    armMeshL.position.set(0, -0.02, 0.32);
    armMeshL.rotation.x = -Math.PI / 2 + 0.18;
    armL.add(armMeshL);

    const armR = armL.clone();
    armR.position.x = -0.44;
    rig.add(armL, armR);

    const legL = new THREE.Group();
    legL.position.set(0.19, 0.78, 0);
    const legMeshL = makeMesh(new THREE.BoxGeometry(0.24, 0.78, 0.26), pantsMat);
    legMeshL.position.y = -0.39;
    legL.add(legMeshL);

    const legR = legL.clone();
    legR.position.x = -0.19;
    rig.add(legL, legR);

    return {
      root: g,
      rig,
      barHeight: 2.45,
      animate(phase, speedRatio, lungeAmount = 0) {
        const amp = 0.1 + speedRatio * 0.52;
        const lunge = clamp(lungeAmount, -1, 1);
        legL.rotation.x = Math.sin(phase) * amp;
        legR.rotation.x = -Math.sin(phase) * amp;
        armL.rotation.x = Math.sin(phase * 0.7) * (0.08 + speedRatio * 0.14) - lunge * 0.42;
        armR.rotation.x = -Math.sin(phase * 0.7) * (0.08 + speedRatio * 0.14) - lunge * 0.42;
        rig.rotation.z = Math.sin(phase) * (0.025 + speedRatio * 0.075);
      }
    };
  }

  function buildGlowingGhoulMesh() {
    const g = new THREE.Group();
    const rig = new THREE.Group();
    g.add(rig);

    const fleshMat = flatMat(0x3f5e36, { emissive: 0x1a3a14, emissiveIntensity: 0.45 });
    const glowMat = flatMat(0xa3e635, { emissive: 0x4ade80, emissiveIntensity: 2.4, roughness: 0.2 });
    const darkMat = flatMat(0x1f2937);

    const torso = makeMesh(new THREE.BoxGeometry(0.68, 0.84, 0.42), fleshMat);
    torso.position.set(0, 1.2, 0.08);
    torso.rotation.x = 0.24;
    rig.add(torso);

    // Glowing radioactive dorsal crystals / pustules
    for (let i = 0; i < 3; i++) {
      const crystal = makeMesh(new THREE.OctahedronGeometry(0.14 + (i === 1 ? 0.05 : 0), 0), glowMat, false, false);
      crystal.position.set((i - 1) * 0.22, 1.56 + (i === 1 ? 0.12 : 0), -0.14);
      rig.add(crystal);
    }

    const chestCore = makeMesh(new THREE.BoxGeometry(0.32, 0.32, 0.46), glowMat, false, false);
    chestCore.position.set(0, 1.24, 0.1);
    rig.add(chestCore);

    const head = makeMesh(new THREE.BoxGeometry(0.46, 0.48, 0.46), fleshMat);
    head.position.set(0, 1.82, 0.22);
    rig.add(head);

    const eyeL = makeMesh(new THREE.BoxGeometry(0.11, 0.08, 0.08), glowMat, false, false);
    eyeL.position.set(0.12, 1.86, 0.45);
    const eyeR = eyeL.clone();
    eyeR.position.x = -0.12;
    rig.add(eyeL, eyeR);

    const armL = new THREE.Group();
    armL.position.set(0.46, 1.48, 0.12);
    const armMeshL = makeMesh(new THREE.BoxGeometry(0.2, 0.78, 0.2), fleshMat);
    armMeshL.position.set(0, -0.25, 0.24);
    armMeshL.rotation.x = -0.75;
    const clawL = makeMesh(new THREE.ConeGeometry(0.09, 0.26, 4), glowMat, false, false);
    clawL.position.set(0, -0.58, 0.56);
    clawL.rotation.x = Math.PI * 0.75;
    armL.add(armMeshL, clawL);

    const armR = armL.clone();
    armR.position.x = -0.46;
    rig.add(armL, armR);

    const legL = new THREE.Group();
    legL.position.set(0.2, 0.8, 0);
    const legMeshL = makeMesh(new THREE.BoxGeometry(0.24, 0.8, 0.26), darkMat);
    legMeshL.position.y = -0.4;
    legL.add(legMeshL);

    const legR = legL.clone();
    legR.position.x = -0.2;
    rig.add(legL, legR);

    return {
      root: g,
      rig,
      barHeight: 2.55,
      animate(phase, speedRatio, lungeAmount = 0) {
        const amp = 0.12 + speedRatio * 0.7;
        const lunge = clamp(lungeAmount, -1, 1);
        legL.rotation.x = Math.sin(phase) * amp;
        legR.rotation.x = -Math.sin(phase) * amp;
        armL.rotation.x = Math.sin(phase) * (0.12 + speedRatio * 0.28) - lunge * 0.65;
        armR.rotation.x = -Math.sin(phase) * (0.12 + speedRatio * 0.28) - lunge * 0.65;
        rig.position.y = 0;
      }
    };
  }

  // ---------------------------------------------------------------------------
  // 4. ROSTER OF 16 ACTIVE PvE MOBS ACROSS ALL 4 OUTER BIOMES
  // ---------------------------------------------------------------------------
  const MOB_TYPES = {
    raptor: {
      label: 'Raptor',
      maxHp: 90,
      patrolSpeed: 3.1,
      chaseSpeed: 6.4,
      deathColor: 0x22c55e,
      gaitBob: 0.14,
      chaseLean: 0.28,
      bankScale: 1.25,
      lungeHop: 5.2,
      lungeImpulse: 8.8,
      build: buildRaptorMesh
    },
    sabretooth: {
      label: 'Sabretooth',
      maxHp: 110,
      patrolSpeed: 3.0,
      chaseSpeed: 6.2,
      deathColor: 0xf59e0b,
      gaitBob: 0.11,
      chaseLean: 0.24,
      bankScale: 1.2,
      lungeHop: 5.0,
      lungeImpulse: 8.5,
      build: buildSabretoothMesh
    },
    polar_bear: {
      label: 'Polar Bear',
      maxHp: 145,
      patrolSpeed: 2.2,
      chaseSpeed: 4.8,
      deathColor: 0x93c5fd,
      gaitBob: 0.08,
      chaseLean: 0.17,
      bankScale: 0.85,
      lungeHop: 3.4,
      lungeImpulse: 6.2,
      build: buildPolarBearMesh
    },
    yeti: {
      label: 'Yeti',
      maxHp: 175,
      patrolSpeed: 2.1,
      chaseSpeed: 4.6,
      deathColor: 0x38bdf8,
      gaitBob: 0.1,
      chaseLean: 0.19,
      bankScale: 0.8,
      lungeHop: 3.8,
      lungeImpulse: 6.6,
      canThrowGrenades: true,
      throwTypes: ['flashbang', 'frag'],
      throwCooldownRange: [11.0, 14.0],
      throwTelegraphColor: 0x38bdf8,
      build: buildYetiMesh
    },
    sand_ninja: {
      label: 'Sand Ninja',
      maxHp: 85,
      patrolSpeed: 3.4,
      chaseSpeed: 6.8,
      deathColor: 0xfbbf24,
      gaitBob: 0.12,
      chaseLean: 0.3,
      bankScale: 1.35,
      lungeHop: 5.4,
      lungeImpulse: 9.2,
      canThrowGrenades: true,
      throwTypes: ['frag', 'flashbang', 'molotov'],
      throwCooldownRange: [8.0, 12.0],
      throwTelegraphColor: 0xf59e0b,
      build: buildSandNinjaMesh
    },
    dune_stalker: {
      label: 'Dune Stalker',
      maxHp: 165,
      patrolSpeed: 2.5,
      chaseSpeed: 5.4,
      deathColor: 0xf97316,
      gaitBob: 0.07,
      chaseLean: 0.15,
      bankScale: 0.9,
      lungeHop: 3.6,
      lungeImpulse: 7.0,
      build: buildDuneStalkerMesh
    },
    zombie: {
      label: 'Zombie',
      maxHp: 95,
      patrolSpeed: 1.9,
      chaseSpeed: 4.3,
      deathColor: 0x84cc16,
      gaitBob: 0.07,
      chaseLean: 0.21,
      bankScale: 0.75,
      lungeHop: 3.0,
      lungeImpulse: 5.4,
      build: buildZombieMesh
    },
    glowing_ghoul: {
      label: 'Glowing Ghoul',
      maxHp: 130,
      patrolSpeed: 2.6,
      chaseSpeed: 5.7,
      deathColor: 0x4ade80,
      gaitBob: 0.12,
      chaseLean: 0.26,
      bankScale: 1.15,
      lungeHop: 4.8,
      lungeImpulse: 8.2,
      canThrowGrenades: true,
      throwTypes: ['molotov', 'frag'],
      throwCooldownRange: [8.5, 13.5],
      throwTelegraphColor: 0x84cc16,
      build: buildGlowingGhoulMesh
    }
  };

  // Expanded 24-mob roster (6 active creatures per outer biome for strong frontier presence):
  // Forest (West): 3 Raptors + 3 Sabretooths
  // Snow (North): 3 Polar Bears + 3 Yetis
  // Desert (South): 4 Sand Ninjas (tactical throwers) + 2 Dune Stalkers
  // Wasteland (East): 3 Zombies + 3 Glowing Ghouls (tactical throwers)
  const SPAWN_ROSTER = [
    // Forest / Wildlands (West)
    { type: 'raptor', biome: 'forest', x: -31, z: -8, patrolR: 4.8 },
    { type: 'raptor', biome: 'forest', x: -37, z: 6, patrolR: 5.2 },
    { type: 'raptor', biome: 'forest', x: -26, z: -13, patrolR: 4.4 },
    { type: 'sabretooth', biome: 'forest', x: -29, z: 10, patrolR: 4.6 },
    { type: 'sabretooth', biome: 'forest', x: -42, z: -4, patrolR: 5.0 },
    { type: 'sabretooth', biome: 'forest', x: -46, z: 9, patrolR: 5.0 },

    // Snow / Whiteout (North)
    { type: 'polar_bear', biome: 'snow', x: -9, z: -31, patrolR: 4.5 },
    { type: 'polar_bear', biome: 'snow', x: 10, z: -34, patrolR: 4.5 },
    { type: 'polar_bear', biome: 'snow', x: -15, z: -42, patrolR: 4.8 },
    { type: 'yeti', biome: 'snow', x: -4, z: -41, patrolR: 5.0 },
    { type: 'yeti', biome: 'snow', x: 8, z: -42, patrolR: 4.8 },
    { type: 'yeti', biome: 'snow', x: 17, z: -28, patrolR: 4.6 },

    // Sunscorch Desert (South)
    { type: 'sand_ninja', biome: 'desert', x: -10, z: 31, patrolR: 5.2 },
    { type: 'sand_ninja', biome: 'desert', x: 11, z: 32, patrolR: 5.2 },
    { type: 'sand_ninja', biome: 'desert', x: 2, z: 42, patrolR: 5.5 },
    { type: 'sand_ninja', biome: 'desert', x: -16, z: 37, patrolR: 5.0 },
    { type: 'dune_stalker', biome: 'desert', x: -6, z: 40, patrolR: 5.0 },
    { type: 'dune_stalker', biome: 'desert', x: 8, z: 45, patrolR: 4.8 },

    // Radioactive Wasteland (East)
    { type: 'zombie', biome: 'wasteland', x: 30, z: -8, patrolR: 4.2 },
    { type: 'zombie', biome: 'wasteland', x: 34, z: 9, patrolR: 4.5 },
    { type: 'zombie', biome: 'wasteland', x: 28, z: 3, patrolR: 4.2 },
    { type: 'glowing_ghoul', biome: 'wasteland', x: 40, z: -10, patrolR: 4.8 },
    { type: 'glowing_ghoul', biome: 'wasteland', x: 43, z: 6, patrolR: 4.8 },
    { type: 'glowing_ghoul', biome: 'wasteland', x: 46, z: -2, patrolR: 5.0 }
  ];

  // Shared subtle dark ground shadow disc (never red — red is strictly human-only)
  const shadowGeo = new THREE.CircleGeometry(0.75, 18);
  shadowGeo.rotateX(-Math.PI / 2);
  const shadowMat = new THREE.MeshBasicMaterial({
    color: 0x090d16,
    transparent: true,
    opacity: 0.34,
    depthWrite: false
  });

  for (let i = 0; i < SPAWN_ROSTER.length; i++) {
    const entry = SPAWN_ROSTER[i];
    const spec = MOB_TYPES[entry.type];
    const built = spec.build();

    const container = new THREE.Group();
    container.name = `pve-mob-${entry.type}-${i}`;
    built.root.rotation.order = 'YXZ';
    container.add(built.root);

    const shadow = new THREE.Mesh(shadowGeo, shadowMat);
    shadow.position.y = 0.04;
    container.add(shadow);

    const hpBar = createHpBar(spec.label, built.barHeight);
    container.add(hpBar.sprite);

    const startY = sampleY(entry.x, entry.z);
    container.position.set(entry.x, startY, entry.z);
    rootGroup.add(container);

    const mob = {
      id: i,
      type: entry.type,
      biome: entry.biome,
      label: spec.label,
      deathColor: spec.deathColor,
      container,
      meshRoot: built.root,
      shadow,
      animate: built.animate,
      hpBar,
      flashMaterials: collectFlashMaterials(built.root),
      fadeMaterials: collectFadeMaterials(built.root),
      lastOpacity: 1.0,

      gaitBob: spec.gaitBob,
      chaseLean: spec.chaseLean,
      bankScale: spec.bankScale,
      lungeHop: spec.lungeHop,
      lungeImpulse: spec.lungeImpulse,

      homeX: entry.x,
      homeZ: entry.z,
      patrolR: entry.patrolR,
      patrolAngle: (i * 1.37) % (Math.PI * 2),
      patrolDir: i % 2 === 0 ? 1 : -1,
      patrolSpeed: spec.patrolSpeed,
      chaseSpeed: spec.chaseSpeed,

      x: entry.x,
      y: startY,
      z: entry.z,
      hopY: 0,
      vy: 0,
      vx: 0,
      vz: 0,
      yaw: 0,
      yawVel: 0,
      bankAngle: 0,
      forwardLean: 0,
      smoothSpeedRatio: 0,
      animPhase: i * 0.9,

      // Tactical grenade throwing & crowd-control status state
      canThrowGrenades: Boolean(spec.canThrowGrenades),
      throwTypes: spec.throwTypes || null,
      throwCooldownRange: spec.throwCooldownRange || [
        MOB_THROW_COOLDOWN_MIN,
        MOB_THROW_COOLDOWN_MAX
      ],
      throwTelegraphColor: spec.throwTelegraphColor || 0xf59e0b,
      throwCooldown: spec.canThrowGrenades ? 2.2 + (i % 4) * 1.1 : Infinity,
      throwWindupTimer: 0,
      pendingThrowType: null,
      throwTargetX: 0,
      throwTargetZ: 0,
      stunTimer: 0,
      slowTimer: 0,
      slowFactor: 1.0,
      emissiveDirty: false,

      // Procedural combat & locomotion animation state
      aggroAnimTimer: 0,
      lungeTimer: 0,
      lungeCooldown: 0.8 + (i % 4) * 0.35,
      lungeLaunched: false,

      // Damped spring hit-recoil & squash state
      recoilPitch: 0,
      recoilPitchVel: 0,
      recoilRoll: 0,
      recoilRollVel: 0,
      squash: 0,
      squashVel: 0,

      // Death collapse & respawn fade-in state
      dying: false,
      deathTimer: 0,
      deathFallDir: i % 2 === 0 ? 1 : -1,
      deathStartPitch: 0,
      deathStartRoll: 0,
      respawnFade: RESPAWN_FADE_DURATION,

      maxHp: spec.maxHp,
      hp: spec.maxHp,
      alive: true,
      aggro: false,
      hitFlash: 0,
      respawnTimer: 0
    };

    enforceSafeBounds(mob);
    mob.y = sampleY(mob.x, mob.z);
    mob.container.position.set(mob.x, mob.y, mob.z);
    mobs.push(mob);
  }

  // ---------------------------------------------------------------------------
  // 5. COMBAT: DAMAGE, KNOCKBACK, HIT-FLASH, EXPLOSION & PULSE ATTACKS
  // ---------------------------------------------------------------------------
  function damageMob(
    mob,
    amount,
    knockX,
    knockZ,
    knockUp = 4.5,
    hitColor = 0xf97316,
    isBurnTick = false
  ) {
    if (!mob.alive) return false;
    const dmg = Math.max(0, Number(amount) || 0);
    if (dmg <= 0) return false;

    const wasAggro = mob.aggro;
    mob.hp = Math.max(0, mob.hp - dmg);
    mob.hitFlash = isBurnTick
      ? Math.max(mob.hitFlash, HIT_FLASH_DURATION * 0.62)
      : HIT_FLASH_DURATION;
    mob.aggro = true;
    mob.vx += knockX;
    mob.vz += knockZ;
    if (knockUp > 0) {
      mob.vy = Math.max(mob.vy, knockUp);
    }

    // Damped spring hit-recoil tilt + scale squash in the mob's local heading frame
    const knockMag = Math.hypot(knockX, knockZ);
    const hitStrength = isBurnTick
      ? clamp(0.28 + dmg / 65, 0.25, 0.65)
      : clamp(0.65 + dmg / 52, 0.6, 1.65);
    const sinY = Math.sin(mob.yaw);
    const cosY = Math.cos(mob.yaw);
    const kx = knockMag > 0.001 ? knockX / knockMag : -sinY;
    const kz = knockMag > 0.001 ? knockZ / knockMag : -cosY;
    const localForward = kx * sinY + kz * cosY;
    const localLeft = kx * cosY - kz * sinY;

    if (!isBurnTick) {
      mob.recoilPitch += localForward * 0.18 * hitStrength;
      mob.recoilPitchVel += localForward * 6.8 * hitStrength;
      mob.recoilRoll += -localLeft * 0.18 * hitStrength;
      mob.recoilRollVel += -localLeft * 6.8 * hitStrength;
    }
    mob.squash -= (isBurnTick ? 0.06 : 0.14) * hitStrength;
    mob.squashVel -= (isBurnTick ? 2.4 : 5.8) * hitStrength;

    if (!wasAggro && mob.hp > 0) {
      mob.aggroAnimTimer = Math.max(mob.aggroAnimTimer, 0.24);
    }

    emitBurst(mob.x, mob.y + 1.15, mob.z, hitColor, isBurnTick ? 7 : 14);

    if (mob.hp <= 0) {
      mob.alive = false;
      mob.aggro = false;
      mob.lungeTimer = 0;
      mob.aggroAnimTimer = 0;
      mob.throwWindupTimer = 0;
      mob.pendingThrowType = null;
      mob.stunTimer = 0;
      mob.slowTimer = 0;
      mob.slowFactor = 1.0;
      mob.respawnTimer = RESPAWN_SECONDS;
      mob.dying = true;
      mob.deathTimer = 0;
      mob.deathFallDir = Math.abs(localLeft) > 0.18 ? (localLeft >= 0 ? -1 : 1) : (mob.id % 2 === 0 ? 1 : -1);
      mob.deathStartPitch = mob.meshRoot.rotation.x;
      mob.deathStartRoll = mob.meshRoot.rotation.z;
      mob.hpBar.sprite.visible = false;
      totalKills += 1;

      // Death burst VFX
      emitBurst(mob.x, mob.y + 1.1, mob.z, mob.deathColor, 32);
      emitRunePulse(mob.x, mob.y + 0.12, mob.z, mob.deathColor, 2.9);
      playSfx('death', 1.0);
      return true;
    }

    mob.hpBar.redraw(mob.hp, mob.maxHp, mob.aggro);
    playSfx('hit', isBurnTick ? 0.45 : 0.85);
    return false;
  }

  function applyExplosion(exp) {
    if (!exp) return { hits: 0, kills: 0 };
    if ((exp.isEnemy || exp.source === 'enemy') && !exp.friendlyFire) {
      return { hits: 0, kills: 0 };
    }

    const isBurnTick = Boolean(exp.isBurnTick || (exp.type && exp.type.isBurnTick));
    const fireNodes =
      Array.isArray(exp.fireNodes) && exp.fireNodes.length > 0 ? exp.fireNodes : null;
    const posSource = exp.position || exp.pos || exp.origin || exp;
    const hasOrigin = readXZ(posSource, _tmpPos);
    if (!fireNodes && !hasOrigin) return { hits: 0, kills: 0 };

    const radius = fireNodes
      ? Math.max(0.5, Number(exp.nodeRadius ?? exp.burnRadius ?? exp.radius ?? 3.2))
      : Math.max(0.5, Number(exp.radius ?? exp.blastRadius ?? 6.5));
    const maxDamage = Math.max(0, Number(exp.damage ?? exp.maxDamage ?? 68));
    const force = isBurnTick
      ? Math.max(0, Number(exp.knockback ?? 0))
      : Math.max(0, Number(exp.knockback ?? exp.force ?? 14.5));
    const color =
      exp.color !== undefined
        ? exp.color
        : exp.type && exp.type.colorHex !== undefined
          ? exp.type.colorHex
          : 0xf97316;

    const slowDuration = !isBurnTick && exp.type ? Math.max(0, Number(exp.type.slowDuration) || 0) : 0;
    const slowFactor =
      !isBurnTick && exp.type && Number.isFinite(exp.type.slowFactor)
        ? clamp(exp.type.slowFactor, 0.1, 1.0)
        : 1.0;
    const stunDuration = !isBurnTick && exp.type ? Math.max(0, Number(exp.type.stunDuration) || 0) : 0;

    let hits = 0;
    let kills = 0;

    for (let i = 0; i < mobs.length; i++) {
      const mob = mobs[i];
      if (!mob.alive) continue;

      let dist = Infinity;
      let dx = 0;
      let dz = 0;

      if (fireNodes) {
        for (let n = 0; n < fireNodes.length; n++) {
          const node = fireNodes[n];
          if (!node) continue;
          const nx0 = Array.isArray(node) ? Number(node[0]) || 0 : Number(node.x) || 0;
          const nz0 = Array.isArray(node) ? Number(node[2]) || 0 : Number(node.z) || 0;
          const ndx = mob.x - nx0;
          const ndz = mob.z - nz0;
          const nd = Math.hypot(ndx, ndz);
          if (nd < dist) {
            dist = nd;
            dx = ndx;
            dz = ndz;
          }
        }
      } else {
        dx = mob.x - _tmpPos.x;
        dz = mob.z - _tmpPos.z;
        dist = Math.hypot(dx, dz);
      }

      // Smooth distance-scaled AoE falloff (exact curve for both direct blasts & Molotov fire-wall ticks)
      const falloff = computeAoEFalloff(dist, radius);
      if (falloff <= 0) continue;

      const dmg = maxDamage * falloff;
      const inv = dist > 0.001 ? 1 / dist : 1;
      const nx = dist > 0.001 ? dx * inv : Math.cos(mob.id);
      const nz = dist > 0.001 ? dz * inv : Math.sin(mob.id);
      const impulse = isBurnTick ? 0 : force * falloff;
      const knockUp = isBurnTick ? 0 : (force > 0 ? 2.2 + falloff * 5.8 : 0);

      if (slowDuration > 0 && slowFactor < 1.0) {
        mob.slowTimer = Math.max(mob.slowTimer, slowDuration * (0.4 + 0.6 * falloff));
        mob.slowFactor = Math.min(mob.slowFactor, slowFactor);
      }
      if (stunDuration > 0) {
        mob.stunTimer = Math.max(mob.stunTimer, stunDuration * (0.35 + 0.65 * falloff));
        mob.throwWindupTimer = 0;
        mob.pendingThrowType = null;
      }

      hits += 1;
      if (
        damageMob(mob, dmg, nx * impulse, nz * impulse, knockUp, color, isBurnTick)
      ) {
        kills += 1;
      }
    }

    return { hits, kills };
  }

  function applyPulseAttack(origin, radius = 6.2, damage = 45) {
    if (!readXZ(origin, _tmpPos)) return { hits: 0, kills: 0 };

    const r = Math.max(0.5, Number(radius) || 6.2);
    const dmgBase = Math.max(1, Number(damage) || 45);
    const force = 11.5;

    let hits = 0;
    let kills = 0;

    for (let i = 0; i < mobs.length; i++) {
      const mob = mobs[i];
      if (!mob.alive) continue;

      const dx = mob.x - _tmpPos.x;
      const dz = mob.z - _tmpPos.z;
      const dist = Math.hypot(dx, dz);
      if (dist > r) continue;

      const falloff = 1 - dist / r;
      const dmg = dmgBase * (0.5 + 0.5 * falloff);
      const inv = dist > 0.001 ? 1 / dist : 1;
      const nx = dist > 0.001 ? dx * inv : Math.cos(mob.id);
      const nz = dist > 0.001 ? dz * inv : Math.sin(mob.id);
      const impulse = force * (0.5 + 0.5 * falloff);

      hits += 1;
      if (damageMob(mob, dmg, nx * impulse, nz * impulse, 4.2, 0x38bdf8)) {
        kills += 1;
      }
    }

    if (hits > 0) {
      playSfx('pulse', 0.9);
    }

    return { hits, kills };
  }

  // ---------------------------------------------------------------------------
  // 6. UPDATE LOOP & STATS
  // ---------------------------------------------------------------------------
  function respawnMob(mob) {
    mob.x = mob.homeX;
    mob.z = mob.homeZ;
    enforceSafeBounds(mob);
    mob.y = sampleY(mob.x, mob.z);
    mob.hopY = 0;
    mob.vx = 0;
    mob.vz = 0;
    mob.vy = 0;
    mob.yawVel = 0;
    mob.bankAngle = 0;
    mob.forwardLean = 0;
    mob.smoothSpeedRatio = 0;
    mob.aggroAnimTimer = 0;
    mob.lungeTimer = 0;
    mob.lungeCooldown = 1.2;
    mob.lungeLaunched = false;
    mob.throwWindupTimer = 0;
    mob.pendingThrowType = null;
    mob.throwCooldown = mob.canThrowGrenades ? 3.0 + Math.random() * 3.0 : Infinity;
    mob.stunTimer = 0;
    mob.slowTimer = 0;
    mob.slowFactor = 1.0;
    mob.emissiveDirty = false;
    mob.recoilPitch = 0;
    mob.recoilPitchVel = 0;
    mob.recoilRoll = 0;
    mob.recoilRollVel = 0;
    mob.squash = 0;
    mob.squashVel = 0;

    mob.hp = mob.maxHp;
    mob.alive = true;
    mob.dying = false;
    mob.deathTimer = 0;
    mob.aggro = false;
    mob.hitFlash = 0;
    mob.respawnTimer = 0;
    mob.respawnFade = 0;

    // Restore emissive materials cleanly and start faded out for smooth respawn fade-in
    for (let m = 0; m < mob.flashMaterials.length; m++) {
      const fm = mob.flashMaterials[m];
      fm.mat.emissive.copy(fm.baseEmissive);
      fm.mat.emissiveIntensity = fm.baseEmissiveIntensity;
    }
    setMobOpacity(mob, 0);

    mob.meshRoot.position.set(0, -0.45, 0);
    mob.meshRoot.rotation.set(0, mob.yaw, 0);
    mob.meshRoot.scale.set(0.35, 0.35, 0.35);
    mob.shadow.scale.setScalar(0.2);
    mob.container.position.set(mob.x, mob.y, mob.z);
    mob.container.visible = true;
    mob.hpBar.sprite.visible = true;
    if (mob.hpBar.sprite.material && 'opacity' in mob.hpBar.sprite.material) {
      mob.hpBar.sprite.material.opacity = 0;
    }
    mob.hpBar.redraw(mob.hp, mob.maxHp, false);
    emitRunePulse(mob.x, mob.y + 0.1, mob.z, mob.deathColor, 2.2);
  }

  function update(dt, t, playerPos, mobThrowHook = null) {
    const safeDt = Math.min(Math.max(Number(dt) || 0, 0), 0.1);
    const time = Number(t) || 0;

    if (globalThrowSpacingTimer > 0) {
      globalThrowSpacingTimer = Math.max(0, globalThrowSpacingTimer - safeDt);
    }

    const frameHook = parseThrowHook(mobThrowHook);
    const activeOnMobThrow = frameHook.onMobThrow || onMobThrowCallback;
    const activeThrowables = frameHook.throwablesSystem || linkedThrowables;
    const hasThrowHook = Boolean(activeOnMobThrow || activeThrowables);

    // 1. Animate all Red Human Player Auras
    updateHumanAuras(time);

    const hasPlayer = readXZ(playerPos, _tmpPos);
    const px = _tmpPos.x;
    const pz = _tmpPos.z;
    const playerInSafeZone = hasPlayer ? Math.hypot(px, pz) <= SAFE_ZONE_RADIUS : true;

    let minDist = Infinity;

    // 2. Update all active PvE Mobs
    for (let i = 0; i < mobs.length; i++) {
      const mob = mobs[i];

      if (!mob.alive) {
        mob.respawnTimer -= safeDt;

        // Smooth death collapse & fade-out animation
        if (mob.dying) {
          mob.deathTimer += safeDt;

          // Let remaining knockback & gravity settle cleanly during collapse
          if (Math.abs(mob.vx) > 0.01 || Math.abs(mob.vz) > 0.01) {
            mob.x += mob.vx * safeDt;
            mob.z += mob.vz * safeDt;
            const damp = Math.exp(-KNOCKBACK_DAMPING * 1.15 * safeDt);
            mob.vx *= damp;
            mob.vz *= damp;
          } else {
            mob.vx = 0;
            mob.vz = 0;
          }
          if (mob.hopY > 0 || mob.vy > 0) {
            mob.hopY += mob.vy * safeDt;
            mob.vy -= GRAVITY * safeDt;
            if (mob.hopY <= 0) {
              mob.hopY = 0;
              mob.vy = 0;
            }
          }
          enforceSafeBounds(mob);
          mob.y = sampleY(mob.x, mob.z);
          mob.container.position.set(mob.x, mob.y + mob.hopY, mob.z);

          const p = clamp(mob.deathTimer / DEATH_COLLAPSE_DURATION, 0, 1);
          const fallT = Math.min(1, p * 1.35);
          const fallEase = 1 - Math.pow(1 - fallT, 3);
          const fadeOut = 1 - smoothstep(0.32, 1.0, p);

          mob.meshRoot.rotation.y = mob.yaw;
          mob.meshRoot.rotation.x = mob.deathStartPitch + (-0.32 - mob.deathStartPitch) * fallEase;
          mob.meshRoot.rotation.z =
            mob.deathStartRoll + (mob.deathFallDir * Math.PI * 0.46 - mob.deathStartRoll) * fallEase;
          mob.meshRoot.position.y = -0.18 * fallEase - 0.16 * (1 - fadeOut);

          const sXZ = 1 + 0.08 * fallEase - 0.18 * (1 - fadeOut);
          const sY = Math.max(0.22, 1 - 0.36 * fallEase - 0.34 * (1 - fadeOut));
          mob.meshRoot.scale.set(sXZ, sY, sXZ);
          setMobOpacity(mob, fadeOut);
          mob.shadow.scale.setScalar(Math.max(0.05, fadeOut));

          // Decay hit-flash cleanly during death collapse
          if (mob.hitFlash > 0) {
            mob.hitFlash = Math.max(0, mob.hitFlash - safeDt);
            const flashFactor = mob.hitFlash / HIT_FLASH_DURATION;
            for (let m = 0; m < mob.flashMaterials.length; m++) {
              const fm = mob.flashMaterials[m];
              if (flashFactor > 0.001) {
                fm.mat.emissive.setHex(0xffffff);
                fm.mat.emissiveIntensity = 1.65 * flashFactor;
              } else {
                fm.mat.emissive.copy(fm.baseEmissive);
                fm.mat.emissiveIntensity = fm.baseEmissiveIntensity;
              }
            }
          }

          if (mob.deathTimer >= DEATH_COLLAPSE_DURATION) {
            mob.dying = false;
            mob.container.visible = false;
          }
        }

        if (mob.respawnTimer <= 0) {
          respawnMob(mob);
        }
        continue;
      }

      // Track distance to player
      let distToPlayer = Infinity;
      if (hasPlayer) {
        distToPlayer = Math.hypot(px - mob.x, pz - mob.z);
        if (distToPlayer < minDist) {
          minDist = distToPlayer;
        }
      }

      // Aggro state transitions + anticipation trigger on aggro entry
      const wasAggro = mob.aggro;
      if (hasPlayer && !playerInSafeZone && distToPlayer <= AGGRO_RANGE) {
        mob.aggro = true;
      } else if (!hasPlayer || playerInSafeZone || distToPlayer > LEASH_RANGE) {
        mob.aggro = false;
      }

      if (!wasAggro && mob.aggro) {
        mob.aggroAnimTimer = AGGRO_ANTICIPATION_DURATION;
        mob.lungeCooldown = Math.max(mob.lungeCooldown, 0.7);
      }

      // Crowd-control status timers (Flashbang stun & slow)
      if (mob.stunTimer > 0) {
        mob.stunTimer = Math.max(0, mob.stunTimer - safeDt);
      }
      if (mob.slowTimer > 0) {
        mob.slowTimer = Math.max(0, mob.slowTimer - safeDt);
        if (mob.slowTimer <= 0) {
          mob.slowFactor = 1.0;
        }
      }

      // Tactical mob grenade throw cooldown & telegraphed windup (10–26m standoff range)
      if (mob.canThrowGrenades && mob.throwCooldown > 0) {
        mob.throwCooldown = Math.max(0, mob.throwCooldown - safeDt);
      }

      let throwSquash = 0;
      let throwPitch = 0;
      let throwPose = 0;
      let throwWindupSlow = 1.0;

      if (
        mob.canThrowGrenades &&
        hasThrowHook &&
        hasPlayer &&
        !playerInSafeZone &&
        mob.stunTimer <= 0 &&
        mob.lungeTimer <= 0 &&
        mob.throwWindupTimer <= 0 &&
        mob.throwCooldown <= 0 &&
        globalThrowSpacingTimer <= 0 &&
        distToPlayer >= MOB_THROW_MIN_RANGE &&
        distToPlayer <= MOB_THROW_MAX_RANGE
      ) {
        const pool =
          Array.isArray(mob.throwTypes) && mob.throwTypes.length > 0
            ? mob.throwTypes
            : ['frag'];
        mob.pendingThrowType = pool[Math.floor(Math.random() * pool.length)];
        mob.throwWindupTimer = MOB_THROW_WINDUP_DURATION;
        mob.throwTargetX = px;
        mob.throwTargetZ = pz;
        globalThrowSpacingTimer = GLOBAL_MOB_THROW_SPACING;
        emitRunePulse(mob.x, mob.y + 0.12, mob.z, mob.throwTelegraphColor, 2.2);
        emitBurst(mob.x, mob.y + 1.65, mob.z, mob.throwTelegraphColor, 10);
      }

      if (mob.throwWindupTimer > 0) {
        if (!hasPlayer || playerInSafeZone || mob.stunTimer > 0) {
          mob.throwWindupTimer = 0;
          mob.pendingThrowType = null;
        } else {
          const elapsed = MOB_THROW_WINDUP_DURATION - mob.throwWindupTimer;
          mob.throwWindupTimer = Math.max(0, mob.throwWindupTimer - safeDt);
          const windupFrac = clamp(elapsed / MOB_THROW_WINDUP_DURATION, 0, 1);

          // Track target during first half of windup, then lock aim so observant players can dodge
          if (windupFrac < 0.52) {
            mob.throwTargetX = px;
            mob.throwTargetZ = pz;
          }

          throwWindupSlow = 0.14;
          const coil = Math.sin(windupFrac * Math.PI * 0.5);
          throwSquash = -0.18 * coil;
          throwPitch = -0.22 * coil;
          throwPose = -0.88 * coil;

          if (mob.throwWindupTimer <= 0) {
            const typeId = mob.pendingThrowType || 'frag';
            mob.pendingThrowType = null;

            const spreadAngle = (Math.random() - 0.5) * 0.14;
            const rawDx = mob.throwTargetX - mob.x;
            const rawDz = mob.throwTargetZ - mob.z;
            const cosS = Math.cos(spreadAngle);
            const sinS = Math.sin(spreadAngle);
            const aimDx = rawDx * cosS - rawDz * sinS;
            const aimDz = rawDx * sinS + rawDz * cosS;

            const origin = new THREE.Vector3(mob.x, mob.y + 1.55, mob.z);
            const dir = new THREE.Vector3(aimDx, 0, aimDz);

            let cbResult;
            if (activeOnMobThrow) {
              try {
                cbResult = activeOnMobThrow(origin, dir, typeId, mob);
              } catch (_) {}
            }
            if (activeThrowables && cbResult !== false) {
              try {
                activeThrowables.throwEnemyGrenade(origin, dir, typeId);
              } catch (_) {}
            }

            totalEnemyThrows += 1;
            emitBurst(origin.x, origin.y, origin.z, mob.throwTelegraphColor, 10);

            const [minCd, maxCd] = mob.throwCooldownRange;
            mob.throwCooldown = minCd + Math.random() * Math.max(0, maxCd - minCd);
            throwPitch = 0.24;
            throwPose = 0.85;
          }
        }
      }

      // Lunge cooldown & combat leap trigger when chasing within strike range
      mob.lungeCooldown = Math.max(0, mob.lungeCooldown - safeDt);
      if (
        mob.aggro &&
        hasPlayer &&
        mob.stunTimer <= 0 &&
        mob.throwWindupTimer <= 0 &&
        mob.lungeTimer <= 0 &&
        mob.lungeCooldown <= 0 &&
        mob.hopY <= 0.02 &&
        distToPlayer > 1.75 &&
        distToPlayer < 5.2
      ) {
        mob.lungeTimer = LUNGE_TOTAL_DURATION;
        mob.lungeLaunched = false;
        mob.lungeCooldown = 2.4 + (mob.id % 3) * 0.45;
      }

      // Evaluate aggro anticipation & lunge phases
      let aggroSquash = 0;
      let aggroPitch = 0;
      if (mob.aggroAnimTimer > 0) {
        const elapsed = AGGRO_ANTICIPATION_DURATION - mob.aggroAnimTimer;
        mob.aggroAnimTimer = Math.max(0, mob.aggroAnimTimer - safeDt);
        const crouchEnd = 0.16;
        if (elapsed < crouchEnd) {
          const p = Math.sin((elapsed / crouchEnd) * Math.PI);
          aggroSquash = -0.2 * p;
          aggroPitch = -0.14 * p;
        } else {
          const p = Math.sin(((elapsed - crouchEnd) / (AGGRO_ANTICIPATION_DURATION - crouchEnd)) * Math.PI);
          aggroSquash = 0.17 * p;
          aggroPitch = 0.12 * p;
          if (elapsed - safeDt < crouchEnd && mob.hopY <= 0.02) {
            mob.vy = Math.max(mob.vy, 3.1);
          }
        }
      }

      let lungeSquash = 0;
      let lungePitch = 0;
      let lungePose = 0;
      let lungeWindupSlow = 1.0;
      if (mob.lungeTimer > 0) {
        const elapsed = LUNGE_TOTAL_DURATION - mob.lungeTimer;
        mob.lungeTimer = Math.max(0, mob.lungeTimer - safeDt);

        if (elapsed < LUNGE_WINDUP_DURATION) {
          // Anticipation coil before leap
          const p = Math.sin((elapsed / LUNGE_WINDUP_DURATION) * Math.PI * 0.5);
          lungeSquash = -0.24 * p;
          lungePitch = -0.18 * p;
          lungePose = -0.65 * p;
          lungeWindupSlow = 0.18;
        } else if (elapsed < LUNGE_WINDUP_DURATION + LUNGE_ACTIVE_DURATION) {
          // Launch impulse once at start of active leap
          if (!mob.lungeLaunched) {
            mob.lungeLaunched = true;
            mob.vx += Math.sin(mob.yaw) * mob.lungeImpulse;
            mob.vz += Math.cos(mob.yaw) * mob.lungeImpulse;
            mob.vy = Math.max(mob.vy, mob.lungeHop);
          }
          const activeP = (elapsed - LUNGE_WINDUP_DURATION) / LUNGE_ACTIVE_DURATION;
          const arc = Math.sin(activeP * Math.PI);
          lungeSquash = 0.22 * arc;
          lungePitch = 0.32 * arc;
          lungePose = arc;
        } else {
          // Landing squash recovery
          const recP =
            (elapsed - LUNGE_WINDUP_DURATION - LUNGE_ACTIVE_DURATION) / LUNGE_RECOVER_DURATION;
          const settle = Math.sin(recP * Math.PI);
          lungeSquash = -0.15 * settle;
          lungePitch = 0.08 * (1 - recP);
          lungePose = 0.25 * (1 - recP);
        }
      }

      // Desired target & movement speed
      let targetX = mob.homeX;
      let targetZ = mob.homeZ;
      let moveSpeed = mob.patrolSpeed;

      if (mob.aggro && hasPlayer) {
        targetX = px;
        targetZ = pz;
        moveSpeed = mob.chaseSpeed * lungeWindupSlow * throwWindupSlow;
      } else {
        // Smooth circular/elliptical biome patrol loop
        const angularSpeed = (mob.patrolSpeed / Math.max(2.0, mob.patrolR)) * 0.65;
        mob.patrolAngle += angularSpeed * safeDt * mob.patrolDir * (mob.stunTimer > 0 ? 0.1 : throwWindupSlow);
        targetX = mob.homeX + Math.cos(mob.patrolAngle) * mob.patrolR;
        targetZ = mob.homeZ + Math.sin(mob.patrolAngle) * mob.patrolR * 0.82;
        moveSpeed = mob.patrolSpeed * throwWindupSlow;
      }

      if (mob.slowTimer > 0) {
        moveSpeed *= mob.slowFactor;
      }
      if (mob.stunTimer > 0) {
        moveSpeed *= 0.08;
      }

      const dx = targetX - mob.x;
      const dz = targetZ - mob.z;
      const dist = Math.hypot(dx, dz);

      let stepSpeed = 0;
      let desiredYaw = mob.yaw;
      let hasDesiredYaw = false;
      const stopRadius = mob.aggro ? 1.85 : 0.35;
      if (dist > stopRadius) {
        const moveDist = Math.min(dist - stopRadius, moveSpeed * safeDt);
        const dirX = dx / dist;
        const dirZ = dz / dist;
        mob.x += dirX * moveDist;
        mob.z += dirZ * moveDist;
        stepSpeed = safeDt > 0.0001 ? moveDist / safeDt : moveSpeed;
        desiredYaw = Math.atan2(dirX, dirZ);
        hasDesiredYaw = true;
      } else if (mob.aggro && hasPlayer && dist > 0.01) {
        // Face player while in melee range
        desiredYaw = Math.atan2(dx, dz);
        hasDesiredYaw = true;
      }

      // Always face player cleanly while telegraphing a grenade throw
      if (mob.throwWindupTimer > 0 && hasPlayer) {
        const aimDx = px - mob.x;
        const aimDz = pz - mob.z;
        if (Math.hypot(aimDx, aimDz) > 0.01) {
          desiredYaw = Math.atan2(aimDx, aimDz);
          hasDesiredYaw = true;
        }
      }

      // Smooth yaw turning with shortest-angle exponential damping
      const prevYaw = mob.yaw;
      if (hasDesiredYaw) {
        const turnRate = mob.aggro ? 11.5 : 6.8;
        const yawAlpha = 1 - Math.exp(-turnRate * safeDt);
        mob.yaw += shortestAngleDiff(mob.yaw, desiredYaw) * yawAlpha;
      }

      // Track smoothed angular velocity for visible lateral turn banking
      const rawYawVel = safeDt > 0.0001 ? shortestAngleDiff(prevYaw, mob.yaw) / safeDt : 0;
      const yawVelAlpha = 1 - Math.exp(-12.0 * safeDt);
      mob.yawVel += (rawYawVel - mob.yawVel) * yawVelAlpha;

      // Apply knockback / lunge velocity & damping
      if (Math.abs(mob.vx) > 0.01 || Math.abs(mob.vz) > 0.01) {
        mob.x += mob.vx * safeDt;
        mob.z += mob.vz * safeDt;
        const damp = Math.exp(-KNOCKBACK_DAMPING * safeDt);
        mob.vx *= damp;
        mob.vz *= damp;
      } else {
        mob.vx = 0;
        mob.vz = 0;
      }

      // Vertical hop / leap physics
      if (mob.hopY > 0 || mob.vy > 0) {
        mob.hopY += mob.vy * safeDt;
        mob.vy -= GRAVITY * safeDt;
        if (mob.hopY <= 0) {
          mob.hopY = 0;
          mob.vy = 0;
        }
      }

      // Keep strictly outside Chicago Loop safe zone (r > 22.5) & on island
      enforceSafeBounds(mob);

      // Update world position
      mob.y = sampleY(mob.x, mob.z);
      mob.container.position.set(mob.x, mob.y + mob.hopY, mob.z);

      // Smooth speed-matched locomotion ratio
      const rawSpeedRatio = clamp(stepSpeed / Math.max(1, mob.chaseSpeed), 0, 1);
      const speedAlpha = 1 - Math.exp(-10.0 * safeDt);
      mob.smoothSpeedRatio += (rawSpeedRatio - mob.smoothSpeedRatio) * speedAlpha;

      // Lateral turn banking (leans into patrol curves & sharp chase turns)
      const targetBank = clamp(
        -mob.yawVel * (0.095 + 0.115 * mob.smoothSpeedRatio) * mob.bankScale,
        -0.36,
        0.36
      );
      const bankAlpha = 1 - Math.exp(-9.5 * safeDt);
      mob.bankAngle += (targetBank - mob.bankAngle) * bankAlpha;

      // Forward chase lean (subtle patrol tilt, pronounced predatory lean when chasing)
      const targetLean = mob.aggro
        ? mob.chaseLean * (0.35 + 0.65 * mob.smoothSpeedRatio)
        : 0.06 * mob.smoothSpeedRatio;
      const leanAlpha = 1 - Math.exp(-8.5 * safeDt);
      mob.forwardLean += (targetLean - mob.forwardLean) * leanAlpha;

      // Damped spring integration for hit-recoil tilt & squash
      stepMobSprings(mob, safeDt);

      // Advance speed-matched gait cycle & run species limb/lunge/throw animation
      mob.animPhase += safeDt * (1.8 + mob.smoothSpeedRatio * 8.8);
      mob.animate(mob.animPhase, mob.smoothSpeedRatio, lungePose || throwPose);

      // Speed-matched gait bobbing + subtle idle breathing
      const gaitBobY =
        Math.abs(Math.sin(mob.animPhase)) * mob.gaitBob * mob.smoothSpeedRatio +
        Math.sin(time * 2.4 + mob.id * 1.1) * 0.018 * (1 - mob.smoothSpeedRatio);
      const stridePitch = Math.sin(mob.animPhase * 2) * 0.032 * mob.smoothSpeedRatio;

      // Respawn fade-in & rise ease
      let respawnScale = 1.0;
      let respawnYOffset = 0.0;
      if (mob.respawnFade < RESPAWN_FADE_DURATION) {
        mob.respawnFade = Math.min(RESPAWN_FADE_DURATION, mob.respawnFade + safeDt);
        const q = clamp(mob.respawnFade / RESPAWN_FADE_DURATION, 0, 1);
        const smoothQ = smoothstep(0, 1, q);
        // Gentle overshoot settle on scale
        const back = 1 + 2.1 * Math.pow(q - 1, 3) + 1.1 * Math.pow(q - 1, 2);
        respawnScale = 0.35 + 0.65 * clamp(back, 0, 1.08);
        respawnYOffset = -0.45 * (1 - smoothQ);
        setMobOpacity(mob, smoothQ);
        if (mob.hpBar.sprite.material && 'opacity' in mob.hpBar.sprite.material) {
          mob.hpBar.sprite.material.opacity = smoothQ;
        }
      }

      // Combine volume-preserving squash-and-stretch (aggro + lunge + throw windup + hit recoil)
      const totalSquash = clamp(mob.squash + aggroSquash + lungeSquash + throwSquash, -0.38, 0.38);
      const scaleY = clamp(1 + totalSquash, 0.62, 1.38);
      const scaleXZ = 1 / Math.sqrt(scaleY);
      const stunSway = mob.stunTimer > 0 ? Math.sin(time * 14 + mob.id) * 0.16 : 0;

      mob.meshRoot.position.y = gaitBobY + respawnYOffset;
      mob.meshRoot.rotation.y = mob.yaw;
      mob.meshRoot.rotation.x =
        mob.forwardLean + stridePitch + aggroPitch + lungePitch + throwPitch + mob.recoilPitch;
      mob.meshRoot.rotation.z = mob.bankAngle + mob.recoilRoll + stunSway;
      mob.meshRoot.scale.set(
        scaleXZ * respawnScale,
        scaleY * respawnScale,
        scaleXZ * respawnScale
      );

      // Keep ground shadow responsive to hop height & respawn fade
      const hopShadowScale = 1 / (1 + mob.hopY * 0.28);
      mob.shadow.scale.setScalar(hopShadowScale * respawnScale);

      // Hit-flash / throw-windup telegraph / flashbang-stun emissive feedback
      if (mob.hitFlash > 0) {
        mob.hitFlash = Math.max(0, mob.hitFlash - safeDt);
        const flashFactor = mob.hitFlash / HIT_FLASH_DURATION;
        if (flashFactor > 0.001) {
          mob.emissiveDirty = true;
          for (let m = 0; m < mob.flashMaterials.length; m++) {
            const fm = mob.flashMaterials[m];
            fm.mat.emissive.setHex(0xffffff);
            fm.mat.emissiveIntensity = 1.65 * flashFactor;
          }
        } else if (mob.throwWindupTimer <= 0 && mob.stunTimer <= 0) {
          mob.emissiveDirty = false;
          for (let m = 0; m < mob.flashMaterials.length; m++) {
            const fm = mob.flashMaterials[m];
            fm.mat.emissive.copy(fm.baseEmissive);
            fm.mat.emissiveIntensity = fm.baseEmissiveIntensity;
          }
        }
      } else if (mob.throwWindupTimer > 0) {
        const pulse = 0.55 + 0.45 * Math.sin(time * 28);
        mob.emissiveDirty = true;
        for (let m = 0; m < mob.flashMaterials.length; m++) {
          const fm = mob.flashMaterials[m];
          fm.mat.emissive.setHex(mob.throwTelegraphColor);
          fm.mat.emissiveIntensity = Math.max(fm.baseEmissiveIntensity, 0.75 + pulse * 0.85);
        }
      } else if (mob.stunTimer > 0) {
        const flash = 0.5 + 0.5 * Math.sin(time * 18);
        mob.emissiveDirty = true;
        for (let m = 0; m < mob.flashMaterials.length; m++) {
          const fm = mob.flashMaterials[m];
          fm.mat.emissive.setHex(0xe0f2fe);
          fm.mat.emissiveIntensity = Math.max(fm.baseEmissiveIntensity, 0.4 + flash * 0.55);
        }
      } else if (mob.emissiveDirty) {
        mob.emissiveDirty = false;
        for (let m = 0; m < mob.flashMaterials.length; m++) {
          const fm = mob.flashMaterials[m];
          fm.mat.emissive.copy(fm.baseEmissive);
          fm.mat.emissiveIntensity = fm.baseEmissiveIntensity;
        }
      }

      // Refresh HP bar color/border if aggro state changed
      mob.hpBar.redraw(mob.hp, mob.maxHp, mob.aggro);
    }

    nearestMobDist = minDist;
  }

  function getStats() {
    let activeMobs = 0;
    let aggroCount = 0;
    for (let i = 0; i < mobs.length; i++) {
      if (mobs[i].alive) {
        activeMobs += 1;
        if (mobs[i].aggro) aggroCount += 1;
      }
    }
    return {
      kills: totalKills,
      activeMobs,
      totalMobs: mobs.length,
      aggroCount,
      enemyThrows: totalEnemyThrows,
      nearestMobDist
    };
  }

  return {
    attachHumanAura,
    applyExplosion,
    applyPulseAttack,
    setThrowablesSystem,
    setOnMobThrow,
    computeFalloff: computeAoEFalloff,
    getStats,
    update
  };
}
