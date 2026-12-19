/**
 * Fluid Procedural Character Animation Enhancer
 * Applies critically-damped spring locomotion physics and full articulated limb animation
 * to any character root group (stride bounce, acceleration lean, turn banking, idle breathing,
 * dash squash-and-stretch + pose tuck, grenade throw anticipation/release/follow-through).
 *
 * STRICT CONTRACT:
 *   - Zero imports.
 *   - export function createFluidAnimator(THREE)
 *     -> { triggerDash(), triggerThrow(), update(charRoot, dt, t, speedRatio, turnRate, isSprinting) }
 *   - Zero per-frame heap allocations; never fights or breaks charInstance.update(t).
 */

export function createFluidAnimator(THREE) {
  // --- Constants ---
  const TWO_PI = Math.PI * 2;
  const MAX_DT = 0.05;
  const THROW_DURATION = 0.44;

  // --- Locomotion blend state ---
  let moveBlend = 0;
  let sprintBlend = 0;
  let speedSmooth = 0;
  let turnSmooth = 0;
  let stridePhase = 0;

  // --- Critically-damped spring states ---
  // Vertical bounce (stride arch + idle breath + dash dip)
  let bouncePos = 0;
  let bounceVel = 0;

  // Forward acceleration & momentum lean (pitch)
  let pitchPos = 0;
  let pitchVel = 0;

  // Lateral turn banking (roll)
  let rollPos = 0;
  let rollVel = 0;

  // Idle breathing cycle
  let breathPos = 0;
  let breathVel = 0;

  // Dash pose tuck (critically-damped silhouette blend)
  let dashTuckTarget = 0;
  let dashTuckPos = 0;
  let dashTuckVel = 0;

  // --- Dash squash-and-stretch underdamped spring (for snappy kinetic rebound) ---
  let dashSpring = 0;
  let dashVel = 0;
  let dashPitchBoost = 0;

  // --- Throw anticipation, release & follow-through state ---
  let throwActive = false;
  let throwTimer = 0;
  let throwYawPos = 0;
  let throwYawVel = 0;
  let throwPitchPos = 0;
  let throwPitchVel = 0;
  let throwRollPos = 0;
  let throwRollVel = 0;
  let throwArmPitchPos = 0;
  let throwArmPitchVel = 0;
  let throwArmRollPos = 0;
  let throwArmRollVel = 0;
  let throwLeftArmPos = 0;
  let throwLeftArmVel = 0;
  let throwSquash = 0;

  // --- Delta-safe transform tracking (cooperates with external yaw / groundY writers) ---
  let lastCharRoot = null;
  let lastFirstChild = null;
  let lastSetPosY = 0;
  let lastAppliedPosY = 0;
  let lastSetYaw = 0;
  let lastAppliedYaw = 0;

  // --- Cached limb rest poses (pre-allocated flat object, zero per-frame allocations) ---
  let lastLimbsRef = null;
  const rest = {
    laRx: 0, laRy: 0, laRz: 0,
    raRx: 0, raRy: 0, raRz: 0,
    llRx: 0, llRy: 0, llRz: 0,
    rlRx: 0, rlRy: 0, rlRz: 0,
    toRx: 0, toRy: 0, toRz: 0, toPy: 0,
    hdRx: 0, hdRy: 0, hdRz: 0,
    grRx: 0, grRy: 0, grRz: 0, grPy: 0,
  };

  // Scratch output slots for analytical critically-damped spring (zero allocations)
  let _sPos = 0;
  let _sVel = 0;

  // --- Pure scalar helpers (zero allocations) ---
  function clamp(v, min, max) {
    return v < min ? min : v > max ? max : v;
  }

  function smoothstep(edge0, edge1, x) {
    const u = clamp((x - edge0) / (edge1 - edge0), 0, 1);
    return u * u * (3 - 2 * u);
  }

  // Exact analytical critically-damped spring step (zeta = 1, unconditionally stable)
  function stepCriticalSpring(pos, vel, target, omega, dt) {
    const x = pos - target;
    const exp = Math.exp(-omega * dt);
    const b = vel + omega * x;
    _sPos = target + (x + b * dt) * exp;
    _sVel = (vel - omega * b * dt) * exp;
    if (Math.abs(_sPos - target) < 1e-5 && Math.abs(_sVel) < 1e-4) {
      _sPos = target;
      _sVel = 0;
    }
  }

  function resolveLimbs(charRoot) {
    if (!charRoot) return null;
    if (charRoot.userData && charRoot.userData.limbs) {
      return charRoot.userData.limbs;
    }
    const child = charRoot.children && charRoot.children.length > 0 ? charRoot.children[0] : null;
    if (child && child.userData && child.userData.limbs) {
      return child.userData.limbs;
    }
    return null;
  }

  function snapshotRestPose(limbs) {
    if (!limbs) return;
    const la = limbs.leftArm;
    const ra = limbs.rightArm;
    const ll = limbs.leftLeg;
    const rl = limbs.rightLeg;
    const to = limbs.torso;
    const hd = limbs.head;
    const gr = limbs.gear;

    if (la && la.rotation) { rest.laRx = la.rotation.x; rest.laRy = la.rotation.y; rest.laRz = la.rotation.z; }
    if (ra && ra.rotation) { rest.raRx = ra.rotation.x; rest.raRy = ra.rotation.y; rest.raRz = ra.rotation.z; }
    if (ll && ll.rotation) { rest.llRx = ll.rotation.x; rest.llRy = ll.rotation.y; rest.llRz = ll.rotation.z; }
    if (rl && rl.rotation) { rest.rlRx = rl.rotation.x; rest.rlRy = rl.rotation.y; rest.rlRz = rl.rotation.z; }
    if (to && to.rotation) {
      rest.toRx = to.rotation.x; rest.toRy = to.rotation.y; rest.toRz = to.rotation.z;
      rest.toPy = to.position ? to.position.y : 0;
    }
    if (hd && hd.rotation) { rest.hdRx = hd.rotation.x; rest.hdRy = hd.rotation.y; rest.hdRz = hd.rotation.z; }
    if (gr && gr.rotation) {
      rest.grRx = gr.rotation.x; rest.grRy = gr.rotation.y; rest.grRz = gr.rotation.z;
      rest.grPy = gr.position ? gr.position.y : 0;
    }
  }

  function triggerDash() {
    // Impulse into forward elongation; underdamped spring rebounds smoothly
    dashSpring = clamp(dashSpring + 0.35, -0.5, 1.0);
    dashVel = clamp(dashVel + 9.5, -12, 14);
    dashPitchBoost = 0.24;
    pitchVel = clamp(pitchVel + 2.6, -6, 6);
    dashTuckTarget = 1.0;
  }

  function triggerThrow() {
    throwActive = true;
    throwTimer = 0;
  }

  function update(charRoot, dt, t, speedRatio, turnRate, isSprinting) {
    if (!charRoot) return;

    const stepDt = dt > 0 ? (dt > MAX_DT ? MAX_DT : dt) : 0;
    if (stepDt === 0) return;

    const time = Number.isFinite(t) ? t : 0;

    // Sanitize inputs
    const rawSpeed = Number.isFinite(speedRatio) ? clamp(speedRatio, 0, 1.35) : 0;
    const clampedSpeed = rawSpeed > 1 ? 1 : rawSpeed;
    const rawTurn = Number.isFinite(turnRate) ? clamp(turnRate, -12, 12) : 0;
    const sprinting = Boolean(isSprinting);

    const firstChild = charRoot.children && charRoot.children.length > 0 ? charRoot.children[0] : null;

    // Detect character or model swap so delta-safe base tracking & limb rest poses reset cleanly
    if (charRoot !== lastCharRoot || firstChild !== lastFirstChild) {
      if (charRoot !== lastCharRoot) {
        lastCharRoot = charRoot;
        lastAppliedPosY = 0;
        lastSetPosY = charRoot.position.y;
        lastAppliedYaw = 0;
        lastSetYaw = charRoot.rotation.y;
      }
      lastFirstChild = firstChild;
      lastLimbsRef = null;
    }

    const limbs = resolveLimbs(charRoot);
    if (limbs && limbs !== lastLimbsRef) {
      lastLimbsRef = limbs;
      snapshotRestPose(limbs);
    }

    // Ensure YXZ rotation order so pitch leans forward (+Z) and roll banks laterally
    // even when charRoot.rotation.y holds world heading yaw.
    if (charRoot.rotation.order !== 'YXZ') {
      charRoot.rotation.order = 'YXZ';
    }

    // -----------------------------------------------------------------------
    // 1. SMOOTH EXPONENTIAL BLEND: IDLE <-> WALK <-> SPRINT
    // -----------------------------------------------------------------------
    const moveRate = clampedSpeed > moveBlend ? 11.5 : 8.5;
    moveBlend += (clampedSpeed - moveBlend) * (1 - Math.exp(-moveRate * stepDt));
    if (moveBlend < 0.0005 && clampedSpeed === 0) moveBlend = 0;

    const targetSprint = sprinting && clampedSpeed > 0.12 ? 1 : 0;
    sprintBlend += (targetSprint - sprintBlend) * (1 - Math.exp(-8.0 * stepDt));
    if (sprintBlend < 0.0005 && targetSprint === 0) sprintBlend = 0;

    const prevSpeedSmooth = speedSmooth;
    speedSmooth += (clampedSpeed - speedSmooth) * (1 - Math.exp(-10.5 * stepDt));
    const accelRate = (speedSmooth - prevSpeedSmooth) / stepDt;
    const accelLean = clamp(accelRate * 0.032, -0.09, 0.12);

    turnSmooth += (rawTurn - turnSmooth) * (1 - Math.exp(-14.0 * stepDt));
    const idleWeight = 1 - moveBlend;

    // -----------------------------------------------------------------------
    // 2. IDLE BREATHING (CRITICALLY-DAMPED SPRING)
    // -----------------------------------------------------------------------
    const breathWave = Math.sin(time * 2.15) * (0.65 + 0.35 * Math.sin(time * 0.65));
    const targetBreath = breathWave * (0.3 + 0.7 * idleWeight);
    stepCriticalSpring(breathPos, breathVel, targetBreath, 7.5, stepDt);
    breathPos = _sPos;
    breathVel = _sVel;

    // -----------------------------------------------------------------------
    // 3. RHYTHMIC VERTICAL STRIDE BOUNCE (CRITICALLY-DAMPED SPRING)
    // -----------------------------------------------------------------------
    const cadence = (9.6 + sprintBlend * 5.4) * (0.32 + 0.68 * moveBlend);
    if (moveBlend > 0.001) {
      stridePhase = (stridePhase + cadence * stepDt) % TWO_PI;
    }

    const sinStride = Math.sin(stridePhase);
    const cosStride = Math.cos(stridePhase);
    const absSinStride = sinStride < 0 ? -sinStride : sinStride;
    // Shaped arch: crisp grounded plant at 0, buoyant peak mid-stride
    const bounceWave = absSinStride * (0.82 + 0.18 * absSinStride);
    const bounceAmp = (0.088 + sprintBlend * 0.062) * moveBlend;
    const targetBounceY =
      bounceWave * bounceAmp +
      breathPos * 0.018 * idleWeight -
      dashTuckPos * 0.055;

    stepCriticalSpring(bouncePos, bounceVel, targetBounceY, 18.0, stepDt);
    bouncePos = _sPos;
    bounceVel = _sVel;

    // Subtle alternating footfall micro-sway (smoothly zero when idle)
    const strideRoll = sinStride * (0.024 + sprintBlend * 0.02) * moveBlend;
    const strideYaw = sinStride * (0.028 + sprintBlend * 0.026) * moveBlend;
    const stridePitch = Math.cos(stridePhase * 2) * (0.013 + sprintBlend * 0.015) * moveBlend;

    // -----------------------------------------------------------------------
    // 4. DASH SQUASH-AND-STRETCH & CRITICALLY-DAMPED POSE TUCK
    // -----------------------------------------------------------------------
    const subDt = stepDt * 0.5;
    const dashK = 220.0;
    const dashC = 17.5;
    for (let i = 0; i < 2; i++) {
      const dashAcc = -dashK * dashSpring - dashC * dashVel;
      dashVel += dashAcc * subDt;
      dashSpring += dashVel * subDt;
    }
    if (Math.abs(dashSpring) < 0.0004 && Math.abs(dashVel) < 0.001) {
      dashSpring = 0;
      dashVel = 0;
    }
    dashPitchBoost *= Math.exp(-10.5 * stepDt);
    if (dashPitchBoost < 0.0005) dashPitchBoost = 0;

    dashTuckTarget *= Math.exp(-6.5 * stepDt);
    if (dashTuckTarget < 0.0005) dashTuckTarget = 0;
    stepCriticalSpring(dashTuckPos, dashTuckVel, dashTuckTarget, 16.0, stepDt);
    dashTuckPos = _sPos;
    dashTuckVel = _sVel;

    // -----------------------------------------------------------------------
    // 5. GRENADE THROW ANTICIPATION, RELEASE & FOLLOW-THROUGH
    // -----------------------------------------------------------------------
    let targetThrowYaw = 0;
    let targetThrowPitch = 0;
    let targetThrowRoll = 0;
    let targetThrowArmPitch = 0;
    let targetThrowArmRoll = 0;
    let targetThrowLeftArm = 0;
    let targetThrowSquash = 0;

    if (throwActive) {
      throwTimer += stepDt;
      if (throwTimer >= THROW_DURATION) {
        throwActive = false;
        throwTimer = 0;
      } else {
        // Phase A (0.00 .. 0.11s): Crisp anticipation wind-up (pull throwing arm & shoulder back)
        // Phase B (0.11 .. 0.24s): Explosive whip forward through release
        // Phase C (0.24 .. 0.44s): Natural follow-through & settle
        if (throwTimer < 0.11) {
          const w = smoothstep(0.0, 0.11, throwTimer);
          targetThrowYaw = -0.42 * w;
          targetThrowPitch = -0.11 * w;
          targetThrowRoll = 0.09 * w;
          targetThrowArmPitch = -2.15 * w;  // cock right arm high & back over shoulder
          targetThrowArmRoll = -0.32 * w;   // abduct right arm slightly outward
          targetThrowLeftArm = -0.55 * w;   // left arm reaches forward for counterbalance
          targetThrowSquash = -0.065 * w;
        } else if (throwTimer < 0.24) {
          const w = smoothstep(0.11, 0.24, throwTimer);
          targetThrowYaw = -0.42 + 0.94 * w;       // whips to +0.52 rad
          targetThrowPitch = -0.11 + 0.31 * w;     // lunges to +0.20 rad
          targetThrowRoll = 0.09 - 0.20 * w;       // leans to -0.11 rad
          targetThrowArmPitch = -2.15 + 3.05 * w;  // whips through release (+0.90 rad forward/down)
          targetThrowArmRoll = -0.32 + 0.48 * w;   // crosses slightly inward (+0.16 rad)
          targetThrowLeftArm = -0.55 + 0.95 * w;   // pulls back (+0.40 rad)
          targetThrowSquash = -0.065 + 0.135 * w;  // stretches slightly on release (+0.07)
        } else {
          const w = smoothstep(0.24, THROW_DURATION, throwTimer);
          const decay = 1 - w;
          targetThrowYaw = 0.52 * decay;
          targetThrowPitch = 0.20 * decay;
          targetThrowRoll = -0.11 * decay;
          targetThrowArmPitch = 0.90 * decay;
          targetThrowArmRoll = 0.16 * decay;
          targetThrowLeftArm = 0.40 * decay;
          targetThrowSquash = 0.07 * decay;
        }
      }
    }

    // Critically-damped high-responsiveness springs for throw upper-body offsets
    const throwOmega = 24.0;
    stepCriticalSpring(throwYawPos, throwYawVel, targetThrowYaw, throwOmega, stepDt);
    throwYawPos = _sPos;
    throwYawVel = _sVel;

    stepCriticalSpring(throwPitchPos, throwPitchVel, targetThrowPitch, throwOmega, stepDt);
    throwPitchPos = _sPos;
    throwPitchVel = _sVel;

    stepCriticalSpring(throwRollPos, throwRollVel, targetThrowRoll, throwOmega, stepDt);
    throwRollPos = _sPos;
    throwRollVel = _sVel;

    stepCriticalSpring(throwArmPitchPos, throwArmPitchVel, targetThrowArmPitch, 26.0, stepDt);
    throwArmPitchPos = _sPos;
    throwArmPitchVel = _sVel;

    stepCriticalSpring(throwArmRollPos, throwArmRollVel, targetThrowArmRoll, 24.0, stepDt);
    throwArmRollPos = _sPos;
    throwArmRollVel = _sVel;

    stepCriticalSpring(throwLeftArmPos, throwLeftArmVel, targetThrowLeftArm, 22.0, stepDt);
    throwLeftArmPos = _sPos;
    throwLeftArmVel = _sVel;

    throwSquash += (targetThrowSquash - throwSquash) * (1 - Math.exp(-18.0 * stepDt));
    if (!throwActive && Math.abs(throwSquash) < 0.0004) throwSquash = 0;

    // -----------------------------------------------------------------------
    // 6. FORWARD ACCELERATION LEAN & TURN BANKING (CRITICALLY-DAMPED SPRINGS)
    // -----------------------------------------------------------------------
    const basePitch = (0.075 + sprintBlend * 0.13) * moveBlend;
    const targetPitch = clamp(
      basePitch + accelLean + dashPitchBoost + breathPos * 0.014 * idleWeight,
      -0.18,
      0.38
    );

    const bankGain = (0.062 + sprintBlend * 0.036) * (0.25 + 0.75 * moveBlend);
    const targetRoll = clamp(-turnSmooth * bankGain, -0.28, 0.28);

    stepCriticalSpring(pitchPos, pitchVel, targetPitch, 12.5, stepDt);
    pitchPos = _sPos;
    pitchVel = _sVel;

    stepCriticalSpring(rollPos, rollVel, targetRoll, 11.5, stepDt);
    rollPos = _sPos;
    rollVel = _sVel;

    // -----------------------------------------------------------------------
    // 7. APPLY ROOT TRANSFORMS TO charRoot (DELTA-SAFE, ZERO ALLOCATIONS)
    // -----------------------------------------------------------------------
    // Vertical bounce + idle breathing (preserves externally driven ground Y if present)
    const curPosY = charRoot.position.y;
    const basePosY =
      Math.abs(curPosY - lastSetPosY) <= 1e-5 ? curPosY - lastAppliedPosY : curPosY;
    const nextPosY = basePosY + bouncePos;
    charRoot.position.y = nextPosY;
    lastSetPosY = nextPosY;
    lastAppliedPosY = bouncePos;

    // When articulated limbs are present, split throw yaw twist between root and torso
    const rootThrowYawScale = limbs && limbs.torso ? 0.42 : 1.0;
    const curYaw = charRoot.rotation.y;
    const baseYaw =
      Math.abs(curYaw - lastSetYaw) <= 1e-5 ? curYaw - lastAppliedYaw : curYaw;
    const totalYawOffset = strideYaw + throwYawPos * rootThrowYawScale;
    const nextYaw = baseYaw + totalYawOffset;
    charRoot.rotation.y = nextYaw;
    lastSetYaw = nextYaw;
    lastAppliedYaw = totalYawOffset;

    // Forward pitch & lateral bank
    const rootPitch = pitchPos + stridePitch + throwPitchPos * (limbs && limbs.torso ? 0.55 : 1.0);
    const rootRoll = rollPos + strideRoll + throwRollPos * (limbs && limbs.torso ? 0.55 : 1.0);
    charRoot.rotation.x = rootPitch;
    charRoot.rotation.z = rootRoll;

    // Volume-preserving squash-and-stretch (dash elongation along +Z + throw pop along +Y)
    const dashClamped = clamp(dashSpring, -0.45, 0.95);
    const sx = clamp(1 - dashClamped * 0.11 - throwSquash * 0.45, 0.8, 1.24);
    const sy = clamp(1 - dashClamped * 0.13 + throwSquash, 0.78, 1.24);
    const sz = clamp(1 + dashClamped * 0.25 - throwSquash * 0.45, 0.8, 1.32);
    charRoot.scale.set(sx, sy, sz);

    // -----------------------------------------------------------------------
    // 8. FULL ARTICULATED LIMB ANIMATION (OPTIONAL userData.limbs)
    // -----------------------------------------------------------------------
    if (limbs) {
      const legAmp = (0.48 + sprintBlend * 0.36) * moveBlend;
      const armAmp = (0.38 + sprintBlend * 0.36) * moveBlend;
      // Dampen gait leg/arm swing slightly during active dash tuck
      const gaitScale = 1 - dashTuckPos * 0.65;

      const legSwing = sinStride * legAmp * gaitScale;
      const armSwing = sinStride * armAmp * gaitScale;
      // Subtle forward lift bias on the swinging leg
      const strideLift = (cosStride * 0.5 + 0.5) * (0.06 + sprintBlend * 0.08) * moveBlend * gaitScale;

      // Counter-swinging legs (+Z forward => negative X rotation swings leg forward)
      const ll = limbs.leftLeg;
      if (ll && ll.rotation) {
        ll.rotation.x = rest.llRx - legSwing - strideLift * (sinStride > 0 ? 1 : 0) + dashTuckPos * 0.42;
        ll.rotation.y = rest.llRy;
        ll.rotation.z = rest.llRz + rollPos * 0.18;
      }

      const rl = limbs.rightLeg;
      if (rl && rl.rotation) {
        rl.rotation.x = rest.rlRx + legSwing - strideLift * (sinStride < 0 ? 1 : 0) + dashTuckPos * 0.22;
        rl.rotation.y = rest.rlRy;
        rl.rotation.z = rest.rlRz + rollPos * 0.18;
      }

      // Counter-swinging arms + idle breathing splay + dash sweep + grenade throw
      const breathArmSplay = breathPos * 0.032 * idleWeight;
      const sprintArmSplay = (0.05 + sprintBlend * 0.08) * moveBlend;

      const la = limbs.leftArm;
      if (la && la.rotation) {
        la.rotation.x =
          rest.laRx +
          armSwing +
          dashTuckPos * 0.62 +
          throwLeftArmPos -
          breathPos * 0.02 * idleWeight;
        la.rotation.y = rest.laRy - sinStride * 0.06 * moveBlend;
        la.rotation.z = rest.laRz + breathArmSplay + sprintArmSplay + dashTuckPos * 0.14;
      }

      const ra = limbs.rightArm;
      if (ra && ra.rotation) {
        // Blend out gait swing smoothly on rightArm while throwing so throw arc reads cleanly
        const throwStrength = clamp(
          Math.abs(throwArmPitchPos) * 0.85 + Math.abs(throwYawPos),
          0,
          1
        );
        const rightGait = -armSwing * (1 - throwStrength * 0.85);
        ra.rotation.x =
          rest.raRx +
          rightGait +
          dashTuckPos * 0.62 * (1 - throwStrength) +
          throwArmPitchPos -
          breathPos * 0.02 * idleWeight;
        ra.rotation.y = rest.raRy + sinStride * 0.06 * moveBlend - throwYawPos * 0.35;
        ra.rotation.z =
          rest.raRz -
          breathArmSplay -
          sprintArmSplay -
          dashTuckPos * 0.14 +
          throwArmRollPos;
      }

      // Torso: counter-twist against hip stride, forward run/dash tuck, idle breathing, throw twist
      const torsoTwist =
        -sinStride * (0.09 + sprintBlend * 0.085) * moveBlend * gaitScale +
        throwYawPos * 0.68;
      const torsoPitch =
        (0.045 + sprintBlend * 0.095) * moveBlend +
        dashTuckPos * 0.24 +
        throwPitchPos * 0.52 +
        breathPos * 0.024 * idleWeight;
      const torsoRoll =
        sinStride * (0.024 + sprintBlend * 0.02) * moveBlend +
        throwRollPos * 0.48;

      const to = limbs.torso;
      if (to && to.rotation) {
        to.rotation.x = rest.toRx + torsoPitch;
        to.rotation.y = rest.toRy + torsoTwist;
        to.rotation.z = rest.toRz + torsoRoll;
        if (to.position) {
          to.position.y = rest.toPy + breathPos * 0.026 * (0.35 + 0.65 * idleWeight) - dashTuckPos * 0.03;
        }
      }

      // Head stabilization: counter-rotate against root lean/bank & torso twist to keep eyes level
      const hd = limbs.head;
      if (hd && hd.rotation) {
        const counterPitch = -(rootPitch * 0.45 + torsoPitch * 0.42 + dashTuckPos * 0.12);
        const counterYaw = -(torsoTwist * 0.58) + clamp(turnSmooth * 0.04, -0.22, 0.22);
        const counterRoll = -(rootRoll * 0.42 + torsoRoll * 0.35);
        hd.rotation.x = rest.hdRx + counterPitch - breathPos * 0.022 * idleWeight;
        hd.rotation.y = rest.hdRy + counterYaw;
        hd.rotation.z = rest.hdRz + counterRoll;
      }

      // Optional gear (backpack, quiver, cloak mount): subtle secondary bounce & sway
      const gr = limbs.gear;
      if (gr && gr.rotation) {
        gr.rotation.x = rest.grRx - bounceVel * 0.035 + dashTuckPos * 0.16;
        gr.rotation.y = rest.grRy - torsoTwist * 0.25;
        gr.rotation.z = rest.grRz - rollPos * 0.22 - sinStride * 0.035 * moveBlend;
        if (gr.position) {
          gr.position.y = rest.grPy - bounceVel * 0.012;
        }
      }
    }
  }

  return {
    triggerDash,
    triggerThrow,
    update,
  };
}
