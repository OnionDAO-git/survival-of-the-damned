/**
 * Fluid Procedural Character Animation Enhancer
 * Applies critically-damped spring locomotion physics and full articulated limb animation
 * to any character root group (smooth stride phase blending, bounce, acceleration lean,
 * turn banking, idle breathing, ADS steady-stance dampening, dash squash-and-stretch +
 * pose tuck, grenade throw anticipation/release/follow-through, tactical reload gesture).
 *
 * STRICT CONTRACT:
 *   - Zero imports.
 *   - export function createFluidAnimator(THREE)
 *     -> { triggerDash(), triggerThrow(), triggerReload(duration?),
 *          update(charRoot, dt, t, speedRatio, turnRate, isSprinting, isAiming = false) }
 *   - Zero per-frame heap allocations; never fights or breaks charInstance.update(t).
 */

export function createFluidAnimator(THREE) {
  // --- Constants ---
  const TWO_PI = Math.PI * 2;
  const PI = Math.PI;
  const MAX_DT = 0.05;
  const THROW_DURATION = 0.44;
  const RELOAD_DEFAULT_DURATION = 1.45;

  // --- Locomotion & stride phase blend state ---
  let moveBlend = 0;
  let sprintBlend = 0;
  let strideBlend = 0;
  let cadenceSmooth = 0;
  let speedSmooth = 0;
  let turnSmooth = 0;
  let stridePhase = 0;

  // --- ADS steady-stance critically-damped spring ---
  let aimPos = 0;
  let aimVel = 0;

  // --- Critically-damped spring states ---
  // Vertical bounce (stride arch + idle breath + ADS brace + dash dip)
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
  let throwSettled = true;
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

  // --- Tactical reload gesture state (4-phase mag swap + bolt rack) ---
  let reloadActive = false;
  let reloadSettled = true;
  let reloadTimer = 0;
  let reloadDuration = RELOAD_DEFAULT_DURATION;
  let reloadWeightPos = 0;
  let reloadWeightVel = 0;
  let reloadRAxPos = 0;
  let reloadRAxVel = 0;
  let reloadRAzPos = 0;
  let reloadRAzVel = 0;
  let reloadLAxPos = 0;
  let reloadLAxVel = 0;
  let reloadLAzPos = 0;
  let reloadLAzVel = 0;
  let reloadTorsoPitchPos = 0;
  let reloadTorsoPitchVel = 0;
  let reloadTorsoYawPos = 0;
  let reloadTorsoYawVel = 0;
  let reloadTorsoRollPos = 0;
  let reloadTorsoRollVel = 0;
  let reloadHeadPitchPos = 0;
  let reloadHeadPitchVel = 0;
  let reloadBouncePos = 0;
  let reloadBounceVel = 0;
  let reloadSquash = 0;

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
    rest.laRx = 0; rest.laRy = 0; rest.laRz = 0;
    rest.raRx = 0; rest.raRy = 0; rest.raRz = 0;
    rest.llRx = 0; rest.llRy = 0; rest.llRz = 0;
    rest.rlRx = 0; rest.rlRy = 0; rest.rlRz = 0;
    rest.toRx = 0; rest.toRy = 0; rest.toRz = 0; rest.toPy = 0;
    rest.hdRx = 0; rest.hdRy = 0; rest.hdRz = 0;
    rest.grRx = 0; rest.grRy = 0; rest.grRz = 0; rest.grPy = 0;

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
    throwSettled = false;
    throwTimer = 0;
  }

  function triggerReload(duration) {
    reloadDuration =
      typeof duration === 'number' && Number.isFinite(duration)
        ? clamp(duration, 0.5, 3.5)
        : RELOAD_DEFAULT_DURATION;
    reloadActive = true;
    reloadSettled = false;
    reloadTimer = 0;
  }

  function update(charRoot, dt, t, speedRatio, turnRate, isSprinting, isAiming = false) {
    if (!charRoot) return;

    const stepDt = dt > 0 ? (dt > MAX_DT ? MAX_DT : dt) : 0;
    if (stepDt === 0) return;

    const time = Number.isFinite(t) ? t : 0;

    // Sanitize inputs
    const rawSpeed = Number.isFinite(speedRatio) ? clamp(speedRatio, 0, 1.35) : 0;
    const clampedSpeed = rawSpeed > 1 ? 1 : rawSpeed;
    const rawTurn = Number.isFinite(turnRate) ? clamp(turnRate, -12, 12) : 0;
    const sprinting = Boolean(isSprinting);
    const aiming = Boolean(isAiming);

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
    // 1. SMOOTH EXPONENTIAL BLEND: IDLE <-> WALK <-> SPRINT + ADS STEADY-STANCE
    // -----------------------------------------------------------------------
    const aimTarget = aiming ? 1 : 0;
    if (aimPos !== aimTarget || aimVel !== 0) {
      stepCriticalSpring(aimPos, aimVel, aimTarget, aiming ? 15.0 : 11.5, stepDt);
      aimPos = _sPos;
      aimVel = _sVel;
    }
    const aimBlend = clamp(aimPos, 0, 1);

    // Steady-stance dampening multipliers (exact 1.0 when aimBlend === 0)
    const aimDampBreath = 1 - aimBlend * 0.68;
    const aimDampBounce = 1 - aimBlend * 0.58;
    const aimDampSway = 1 - aimBlend * 0.65;
    const aimDampLean = 1 - aimBlend * 0.55;
    const aimDampLeg = 1 - aimBlend * 0.30;
    const aimDampArm = 1 - aimBlend * 0.80;
    const aimDampGear = 1 - aimBlend * 0.55;

    const moveRate = clampedSpeed > moveBlend ? 11.5 : 8.5;
    moveBlend += (clampedSpeed - moveBlend) * (1 - Math.exp(-moveRate * stepDt));
    if (moveBlend < 0.0005 && clampedSpeed === 0) moveBlend = 0;

    // Suppress sprint posture smoothly while ADS aiming
    const targetSprint = sprinting && !aiming && clampedSpeed > 0.12 ? 1 : 0;
    sprintBlend += (targetSprint - sprintBlend) * (1 - Math.exp(-8.0 * stepDt));
    if (sprintBlend < 0.0005 && targetSprint === 0) sprintBlend = 0;

    // Smooth gait amplitude envelope for silky idle <-> walk <-> sprint <-> ADS transitions
    const strideRate = moveBlend > strideBlend ? 10.5 : 8.5;
    strideBlend += (moveBlend - strideBlend) * (1 - Math.exp(-strideRate * stepDt));
    if (strideBlend < 0.0005 && moveBlend === 0) strideBlend = 0;

    const prevSpeedSmooth = speedSmooth;
    speedSmooth += (clampedSpeed - speedSmooth) * (1 - Math.exp(-10.5 * stepDt));
    const accelRate = (speedSmooth - prevSpeedSmooth) / stepDt;
    const accelLean = clamp(accelRate * 0.032, -0.09, 0.12) * aimDampLean;

    turnSmooth += (rawTurn - turnSmooth) * (1 - Math.exp(-14.0 * stepDt));
    const idleWeight = 1 - moveBlend;

    // -----------------------------------------------------------------------
    // 2. IDLE BREATHING (CRITICALLY-DAMPED SPRING, STEADIED DURING ADS)
    // -----------------------------------------------------------------------
    const breathWave = Math.sin(time * 2.15) * (0.65 + 0.35 * Math.sin(time * 0.65));
    const targetBreath = breathWave * (0.3 + 0.7 * idleWeight) * aimDampBreath;
    stepCriticalSpring(breathPos, breathVel, targetBreath, 7.5, stepDt);
    breathPos = _sPos;
    breathVel = _sVel;

    // -----------------------------------------------------------------------
    // 3. SMOOTH STRIDE PHASE BLENDING & VERTICAL STRIDE BOUNCE
    // -----------------------------------------------------------------------
    const isMovingInput = clampedSpeed > 0.02;
    const targetCadence = isMovingInput
      ? (9.6 + sprintBlend * 5.4) * (0.32 + 0.68 * moveBlend) * (1 - aimBlend * 0.16)
      : 0;
    const cadenceRate = isMovingInput ? 10.5 : 9.0;
    cadenceSmooth += (targetCadence - cadenceSmooth) * (1 - Math.exp(-cadenceRate * stepDt));
    if (cadenceSmooth < 0.001 && targetCadence === 0) cadenceSmooth = 0;

    // Smooth C-infinity foot-plant phase settling toward sin(stridePhase) === 0 (0 or PI) on stop
    const settleWeight =
      (1 - smoothstep(0.0, 0.22, clampedSpeed)) * smoothstep(0.55, 0.0, moveBlend);
    const plantPull = settleWeight > 0.0001 ? -5.5 * settleWeight * Math.sin(stridePhase * 2) : 0;

    if (cadenceSmooth > 0 || plantPull !== 0) {
      stridePhase += (cadenceSmooth + plantPull) * stepDt;
      while (stridePhase >= TWO_PI) stridePhase -= TWO_PI;
      while (stridePhase < 0) stridePhase += TWO_PI;
    }

    let sinStride = Math.sin(stridePhase);
    let cosStride = Math.cos(stridePhase);
    if (moveBlend === 0 && cadenceSmooth === 0 && Math.abs(sinStride) < 0.002) {
      stridePhase = cosStride >= 0 ? 0 : PI;
      sinStride = 0;
      cosStride = stridePhase === 0 ? 1 : -1;
    }

    const absSinStride = sinStride < 0 ? -sinStride : sinStride;
    // Shaped arch: crisp grounded plant at 0, buoyant peak mid-stride
    const bounceWave = absSinStride * (0.82 + 0.18 * absSinStride);
    const bounceAmp = (0.088 + sprintBlend * 0.062) * strideBlend * aimDampBounce;
    const targetBounceY =
      bounceWave * bounceAmp +
      breathPos * 0.018 * idleWeight -
      aimBlend * 0.045 -
      dashTuckPos * 0.055 +
      reloadBouncePos;

    stepCriticalSpring(bouncePos, bounceVel, targetBounceY, 18.0, stepDt);
    bouncePos = _sPos;
    bounceVel = _sVel;

    // Subtle alternating footfall micro-sway (smoothly dampened during ADS, zero when idle)
    const strideRoll = sinStride * (0.024 + sprintBlend * 0.02) * strideBlend * aimDampSway;
    const strideYaw = sinStride * (0.028 + sprintBlend * 0.026) * strideBlend * aimDampSway;
    const stridePitch =
      Math.cos(stridePhase * 2) * (0.013 + sprintBlend * 0.015) * strideBlend * aimDampSway;

    // -----------------------------------------------------------------------
    // 4. DASH SQUASH-AND-STRETCH & CRITICALLY-DAMPED POSE TUCK
    // -----------------------------------------------------------------------
    if (dashSpring !== 0 || dashVel !== 0) {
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
    }
    if (dashPitchBoost !== 0) {
      dashPitchBoost *= Math.exp(-10.5 * stepDt);
      if (dashPitchBoost < 0.0005) dashPitchBoost = 0;
    }

    if (dashTuckTarget !== 0) {
      dashTuckTarget *= Math.exp(-6.5 * stepDt);
      if (dashTuckTarget < 0.0005) dashTuckTarget = 0;
    }
    if (dashTuckPos !== dashTuckTarget || dashTuckVel !== 0) {
      stepCriticalSpring(dashTuckPos, dashTuckVel, dashTuckTarget, 16.0, stepDt);
      dashTuckPos = _sPos;
      dashTuckVel = _sVel;
    }

    // -----------------------------------------------------------------------
    // 5. GRENADE THROW ANTICIPATION, RELEASE & FOLLOW-THROUGH
    // -----------------------------------------------------------------------
    if (!throwSettled) {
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
            targetThrowArmPitch = -2.15 * w; // cock right arm high & back over shoulder
            targetThrowArmRoll = -0.32 * w; // abduct right arm slightly outward
            targetThrowLeftArm = -0.55 * w; // left arm reaches forward for counterbalance
            targetThrowSquash = -0.065 * w;
          } else if (throwTimer < 0.24) {
            const w = smoothstep(0.11, 0.24, throwTimer);
            targetThrowYaw = -0.42 + 0.94 * w; // whips to +0.52 rad
            targetThrowPitch = -0.11 + 0.31 * w; // lunges to +0.20 rad
            targetThrowRoll = 0.09 - 0.20 * w; // leans to -0.11 rad
            targetThrowArmPitch = -2.15 + 3.05 * w; // whips through release (+0.90 rad forward/down)
            targetThrowArmRoll = -0.32 + 0.48 * w; // crosses slightly inward (+0.16 rad)
            targetThrowLeftArm = -0.55 + 0.95 * w; // pulls back (+0.40 rad)
            targetThrowSquash = -0.065 + 0.135 * w; // stretches slightly on release (+0.07)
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

      if (
        !throwActive &&
        throwYawPos === 0 && throwYawVel === 0 &&
        throwPitchPos === 0 && throwPitchVel === 0 &&
        throwRollPos === 0 && throwRollVel === 0 &&
        throwArmPitchPos === 0 && throwArmPitchVel === 0 &&
        throwArmRollPos === 0 && throwArmRollVel === 0 &&
        throwLeftArmPos === 0 && throwLeftArmVel === 0 &&
        throwSquash === 0
      ) {
        throwSettled = true;
      }
    }

    // -----------------------------------------------------------------------
    // 6. TACTICAL RELOAD GESTURE (MAG EJECT -> SEAT -> BOLT RACK -> SETTLE)
    // -----------------------------------------------------------------------
    if (!reloadSettled) {
      let targetReloadWeight = 0;
      let targetReloadRAx = 0;
      let targetReloadRAz = 0;
      let targetReloadLAx = 0;
      let targetReloadLAz = 0;
      let targetReloadTorsoPitch = 0;
      let targetReloadTorsoYaw = 0;
      let targetReloadTorsoRoll = 0;
      let targetReloadHeadPitch = 0;
      let targetReloadBounce = 0;
      let targetReloadSquash = 0;

      if (reloadActive) {
        reloadTimer += stepDt;
        if (reloadTimer >= reloadDuration) {
          reloadActive = false;
          reloadTimer = 0;
        } else {
          const p = reloadTimer / reloadDuration;
          if (p < 0.22) {
            // Phase 1: Cant weapon across chest & eject spent magazine
            const w = smoothstep(0.0, 0.22, p);
            targetReloadWeight = w;
            targetReloadRAx = -0.82 * w;
            targetReloadRAz = 0.26 * w;
            targetReloadLAx = -0.58 * w;
            targetReloadLAz = -0.22 * w;
            targetReloadTorsoPitch = 0.10 * w;
            targetReloadTorsoYaw = 0.16 * w;
            targetReloadTorsoRoll = -0.06 * w;
            targetReloadHeadPitch = 0.11 * w;
            targetReloadBounce = -0.024 * w;
            targetReloadSquash = -0.015 * w;
          } else if (p < 0.38) {
            // Phase 2a: Support hand dips smoothly to belt pouch for fresh magazine
            const w = smoothstep(0.22, 0.38, p);
            targetReloadWeight = 1.0;
            targetReloadRAx = -0.82 - 0.06 * w;
            targetReloadRAz = 0.26 + 0.04 * w;
            targetReloadLAx = -0.58 + 0.40 * w;
            targetReloadLAz = -0.22 + 0.30 * w;
            targetReloadTorsoPitch = 0.10 + 0.02 * w;
            targetReloadTorsoYaw = 0.16 + 0.04 * w;
            targetReloadTorsoRoll = -0.06 - 0.02 * w;
            targetReloadHeadPitch = 0.11 + 0.02 * w;
            targetReloadBounce = -0.024 - 0.006 * w;
            targetReloadSquash = -0.015 - 0.005 * w;
          } else if (p < 0.56) {
            // Phase 2b: Crisp sweep upward to seat fresh magazine into receiver
            const w = smoothstep(0.38, 0.56, p);
            targetReloadWeight = 1.0;
            targetReloadRAx = -0.88 - 0.08 * w;
            targetReloadRAz = 0.30 - 0.02 * w;
            targetReloadLAx = -0.18 - 0.80 * w;
            targetReloadLAz = 0.08 - 0.42 * w;
            targetReloadTorsoPitch = 0.12 - 0.03 * w;
            targetReloadTorsoYaw = 0.20 - 0.02 * w;
            targetReloadTorsoRoll = -0.08 + 0.04 * w;
            targetReloadHeadPitch = 0.13 - 0.03 * w;
            targetReloadBounce = -0.030 + 0.042 * w;
            targetReloadSquash = -0.020 + 0.038 * w;
          } else if (p < 0.78) {
            // Phase 3: Charging-handle bolt rack & tactical head lift back onto horizon
            const w = smoothstep(0.56, 0.78, p);
            const rackPulse = Math.sin(w * PI);
            targetReloadWeight = 1.0;
            targetReloadRAx = -0.96 + 0.20 * w;
            targetReloadRAz = 0.28 - 0.10 * w;
            targetReloadLAx = -0.98 + 0.24 * w - 0.16 * rackPulse;
            targetReloadLAz = -0.34 + 0.16 * w;
            targetReloadTorsoPitch = 0.09 - 0.05 * w;
            targetReloadTorsoYaw = 0.18 - 0.26 * w;
            targetReloadTorsoRoll = -0.04 + 0.07 * w;
            targetReloadHeadPitch = 0.10 - 0.11 * w;
            targetReloadBounce = 0.012 - 0.020 * w;
            targetReloadSquash = 0.018 + 0.006 * w;
          } else {
            // Phase 4: Silky settle back into active combat or ADS stance
            const decay = 1 - smoothstep(0.78, 1.0, p);
            targetReloadWeight = decay;
            targetReloadRAx = -0.76 * decay;
            targetReloadRAz = 0.18 * decay;
            targetReloadLAx = -0.74 * decay;
            targetReloadLAz = -0.18 * decay;
            targetReloadTorsoPitch = 0.04 * decay;
            targetReloadTorsoYaw = -0.08 * decay;
            targetReloadTorsoRoll = 0.03 * decay;
            targetReloadHeadPitch = -0.01 * decay;
            targetReloadBounce = -0.008 * decay;
            targetReloadSquash = 0.024 * decay;
          }
        }
      }

      const reloadArmOmega = 20.0;
      const reloadBodyOmega = 16.5;

      stepCriticalSpring(reloadWeightPos, reloadWeightVel, targetReloadWeight, 16.0, stepDt);
      reloadWeightPos = _sPos;
      reloadWeightVel = _sVel;

      stepCriticalSpring(reloadRAxPos, reloadRAxVel, targetReloadRAx, reloadArmOmega, stepDt);
      reloadRAxPos = _sPos;
      reloadRAxVel = _sVel;

      stepCriticalSpring(reloadRAzPos, reloadRAzVel, targetReloadRAz, reloadArmOmega, stepDt);
      reloadRAzPos = _sPos;
      reloadRAzVel = _sVel;

      stepCriticalSpring(reloadLAxPos, reloadLAxVel, targetReloadLAx, reloadArmOmega, stepDt);
      reloadLAxPos = _sPos;
      reloadLAxVel = _sVel;

      stepCriticalSpring(reloadLAzPos, reloadLAzVel, targetReloadLAz, reloadArmOmega, stepDt);
      reloadLAzPos = _sPos;
      reloadLAzVel = _sVel;

      stepCriticalSpring(reloadTorsoPitchPos, reloadTorsoPitchVel, targetReloadTorsoPitch, reloadBodyOmega, stepDt);
      reloadTorsoPitchPos = _sPos;
      reloadTorsoPitchVel = _sVel;

      stepCriticalSpring(reloadTorsoYawPos, reloadTorsoYawVel, targetReloadTorsoYaw, reloadBodyOmega, stepDt);
      reloadTorsoYawPos = _sPos;
      reloadTorsoYawVel = _sVel;

      stepCriticalSpring(reloadTorsoRollPos, reloadTorsoRollVel, targetReloadTorsoRoll, reloadBodyOmega, stepDt);
      reloadTorsoRollPos = _sPos;
      reloadTorsoRollVel = _sVel;

      stepCriticalSpring(reloadHeadPitchPos, reloadHeadPitchVel, targetReloadHeadPitch, reloadBodyOmega, stepDt);
      reloadHeadPitchPos = _sPos;
      reloadHeadPitchVel = _sVel;

      stepCriticalSpring(reloadBouncePos, reloadBounceVel, targetReloadBounce, reloadBodyOmega, stepDt);
      reloadBouncePos = _sPos;
      reloadBounceVel = _sVel;

      reloadSquash += (targetReloadSquash - reloadSquash) * (1 - Math.exp(-16.0 * stepDt));
      if (!reloadActive && Math.abs(reloadSquash) < 0.0004) reloadSquash = 0;

      if (
        !reloadActive &&
        reloadWeightPos === 0 && reloadWeightVel === 0 &&
        reloadRAxPos === 0 && reloadRAxVel === 0 &&
        reloadRAzPos === 0 && reloadRAzVel === 0 &&
        reloadLAxPos === 0 && reloadLAxVel === 0 &&
        reloadLAzPos === 0 && reloadLAzVel === 0 &&
        reloadTorsoPitchPos === 0 && reloadTorsoPitchVel === 0 &&
        reloadTorsoYawPos === 0 && reloadTorsoYawVel === 0 &&
        reloadTorsoRollPos === 0 && reloadTorsoRollVel === 0 &&
        reloadHeadPitchPos === 0 && reloadHeadPitchVel === 0 &&
        reloadBouncePos === 0 && reloadBounceVel === 0 &&
        reloadSquash === 0
      ) {
        reloadSettled = true;
      }
    }

    const reloadWeight = clamp(reloadWeightPos, 0, 1);

    // -----------------------------------------------------------------------
    // 7. FORWARD ACCELERATION LEAN & TURN BANKING (CRITICALLY-DAMPED SPRINGS)
    // -----------------------------------------------------------------------
    const basePitch = (0.075 + sprintBlend * 0.13) * moveBlend * aimDampLean;
    const targetPitch = clamp(
      basePitch + accelLean + dashPitchBoost + breathPos * 0.014 * idleWeight,
      -0.18,
      0.38
    );

    const bankGain = (0.062 + sprintBlend * 0.036) * (0.25 + 0.75 * moveBlend) * aimDampLean;
    const targetRoll = clamp(-turnSmooth * bankGain, -0.28, 0.28);

    stepCriticalSpring(pitchPos, pitchVel, targetPitch, 12.5, stepDt);
    pitchPos = _sPos;
    pitchVel = _sVel;

    stepCriticalSpring(rollPos, rollVel, targetRoll, 11.5, stepDt);
    rollPos = _sPos;
    rollVel = _sVel;

    // -----------------------------------------------------------------------
    // 8. APPLY ROOT TRANSFORMS TO charRoot (DELTA-SAFE, ZERO ALLOCATIONS)
    // -----------------------------------------------------------------------
    const hasTorso = Boolean(limbs && limbs.torso);

    // Vertical bounce + idle breathing + ADS crouch + reload bounce (preserves external ground Y)
    const curPosY = charRoot.position.y;
    const basePosY =
      Math.abs(curPosY - lastSetPosY) <= 1e-5 ? curPosY - lastAppliedPosY : curPosY;
    const nextPosY = basePosY + bouncePos;
    charRoot.position.y = nextPosY;
    lastSetPosY = nextPosY;
    lastAppliedPosY = bouncePos;

    // Split throw/reload yaw twist cleanly between root and torso when articulated limbs exist
    const rootThrowYawScale = hasTorso ? 0.42 : 1.0;
    const rootReloadScale = hasTorso ? 0.28 : 1.0;
    const curYaw = charRoot.rotation.y;
    const baseYaw =
      Math.abs(curYaw - lastSetYaw) <= 1e-5 ? curYaw - lastAppliedYaw : curYaw;
    const totalYawOffset =
      strideYaw + throwYawPos * rootThrowYawScale + reloadTorsoYawPos * rootReloadScale;
    const nextYaw = baseYaw + totalYawOffset;
    charRoot.rotation.y = nextYaw;
    lastSetYaw = nextYaw;
    lastAppliedYaw = totalYawOffset;

    // Forward pitch & lateral bank
    const rootThrowAtten = hasTorso ? 0.55 : 1.0;
    const rootPitch =
      pitchPos +
      stridePitch +
      throwPitchPos * rootThrowAtten +
      reloadTorsoPitchPos * rootReloadScale;
    const rootRoll =
      rollPos +
      strideRoll +
      throwRollPos * rootThrowAtten +
      reloadTorsoRollPos * rootReloadScale;
    charRoot.rotation.x = rootPitch;
    charRoot.rotation.z = rootRoll;

    // Volume-preserving squash-and-stretch (dash elongation + throw pop + subtle reload bolt pop)
    const dashClamped = clamp(dashSpring, -0.45, 0.95);
    const totalSquash = throwSquash + reloadSquash;
    const sx = clamp(1 - dashClamped * 0.11 - totalSquash * 0.45, 0.8, 1.24);
    const sy = clamp(1 - dashClamped * 0.13 + totalSquash, 0.78, 1.24);
    const sz = clamp(1 + dashClamped * 0.25 - totalSquash * 0.45, 0.8, 1.32);
    charRoot.scale.set(sx, sy, sz);

    // -----------------------------------------------------------------------
    // 9. FULL ARTICULATED LIMB ANIMATION (OPTIONAL userData.limbs)
    // -----------------------------------------------------------------------
    if (limbs) {
      const legAmp = (0.48 + sprintBlend * 0.36) * strideBlend * aimDampLeg;
      const armAmp = (0.38 + sprintBlend * 0.36) * strideBlend * aimDampArm;
      // Dampen gait leg/arm swing slightly during active dash tuck
      const gaitScale = 1 - dashTuckPos * 0.65;

      const legSwing = sinStride * legAmp * gaitScale;
      const armSwing = sinStride * armAmp * gaitScale;

      // C1-continuous forward swing lift (zero discontinuity across sinStride === 0)
      const sinSq = sinStride * sinStride;
      const leftLift = sinStride > 0 ? sinSq : 0;
      const rightLift = sinStride < 0 ? sinSq : 0;
      const strideLiftAmp = (0.08 + sprintBlend * 0.09) * strideBlend * gaitScale * aimDampLeg;

      // Counter-swinging legs (+Z forward => negative X rotation swings leg forward)
      const ll = limbs.leftLeg;
      if (ll && ll.rotation) {
        ll.rotation.x = rest.llRx - legSwing - strideLiftAmp * leftLift + dashTuckPos * 0.42;
        ll.rotation.y = rest.llRy;
        ll.rotation.z = rest.llRz + rollPos * 0.18;
      }

      const rl = limbs.rightLeg;
      if (rl && rl.rotation) {
        rl.rotation.x = rest.rlRx + legSwing - strideLiftAmp * rightLift + dashTuckPos * 0.22;
        rl.rotation.y = rest.rlRy;
        rl.rotation.z = rest.rlRz + rollPos * 0.18;
      }

      // Throw priority & reload/ADS arm coordination envelopes (smooth [0, 1])
      const throwStrength = clamp(
        Math.abs(throwArmPitchPos) * 0.85 + Math.abs(throwYawPos),
        0,
        1
      );
      const reloadArmMask = 1 - reloadWeight * 0.88;
      const aimArmMask = aimBlend * (1 - throwStrength) * (1 - reloadWeight * 0.85);
      const reloadPriorityMask = 1 - throwStrength * 0.85;

      // Counter-swinging arms + idle breathing splay + ADS sight brace + reload + throw
      const breathArmSplay = breathPos * 0.032 * idleWeight * (1 - reloadWeight * 0.7);
      const sprintArmSplay = (0.05 + sprintBlend * 0.08) * strideBlend * aimDampArm * reloadArmMask;

      const la = limbs.leftArm;
      if (la && la.rotation) {
        const leftGait = armSwing * reloadArmMask * (1 - throwStrength * 0.5);
        la.rotation.x =
          rest.laRx +
          leftGait +
          dashTuckPos * 0.62 * reloadArmMask * (1 - aimBlend * 0.5) +
          throwLeftArmPos -
          aimArmMask * 0.84 +
          reloadLAxPos * reloadPriorityMask -
          breathPos * 0.02 * idleWeight;
        la.rotation.y =
          rest.laRy - sinStride * 0.06 * strideBlend * aimDampArm * reloadArmMask;
        la.rotation.z =
          rest.laRz +
          breathArmSplay +
          sprintArmSplay +
          dashTuckPos * 0.14 * reloadArmMask -
          aimArmMask * 0.28 +
          reloadLAzPos * reloadPriorityMask;
      }

      const ra = limbs.rightArm;
      if (ra && ra.rotation) {
        const rightGait = -armSwing * (1 - throwStrength * 0.85) * reloadArmMask;
        ra.rotation.x =
          rest.raRx +
          rightGait +
          dashTuckPos * 0.62 * (1 - throwStrength) * reloadArmMask * (1 - aimBlend * 0.5) +
          throwArmPitchPos -
          aimArmMask * 0.90 +
          reloadRAxPos * reloadPriorityMask -
          breathPos * 0.02 * idleWeight;
        ra.rotation.y =
          rest.raRy +
          sinStride * 0.06 * strideBlend * aimDampArm * reloadArmMask -
          throwYawPos * 0.35;
        ra.rotation.z =
          rest.raRz -
          breathArmSplay -
          sprintArmSplay -
          dashTuckPos * 0.14 * reloadArmMask +
          throwArmRollPos +
          aimArmMask * 0.14 +
          reloadRAzPos * reloadPriorityMask;
      }

      // Torso: stride counter-twist, forward run/dash tuck, ADS bladed brace, reload cant, throw twist
      const torsoTwist =
        -sinStride * (0.09 + sprintBlend * 0.085) * strideBlend * gaitScale * aimDampSway +
        throwYawPos * 0.68 -
        aimBlend * 0.18 * (1 - throwStrength) * (1 - reloadWeight * 0.5) +
        reloadTorsoYawPos * 0.72 * reloadPriorityMask;
      const torsoPitch =
        (0.045 + sprintBlend * 0.095) * moveBlend * aimDampLean +
        dashTuckPos * 0.24 +
        throwPitchPos * 0.52 +
        aimBlend * 0.055 * (1 - throwStrength) +
        reloadTorsoPitchPos * 0.72 * reloadPriorityMask +
        breathPos * 0.024 * idleWeight;
      const torsoRoll =
        sinStride * (0.024 + sprintBlend * 0.02) * strideBlend * aimDampSway +
        throwRollPos * 0.48 +
        reloadTorsoRollPos * 0.72 * reloadPriorityMask;

      const to = limbs.torso;
      if (to && to.rotation) {
        to.rotation.x = rest.toRx + torsoPitch;
        to.rotation.y = rest.toRy + torsoTwist;
        to.rotation.z = rest.toRz + torsoRoll;
        if (to.position) {
          to.position.y =
            rest.toPy +
            breathPos * 0.026 * (0.35 + 0.65 * idleWeight) -
            dashTuckPos * 0.03 -
            aimBlend * 0.018;
        }
      }

      // Head stabilization: enhanced ADS sight-line lock + reload glance + horizon counter-rotation
      const hd = limbs.head;
      if (hd && hd.rotation) {
        const pitchStab = 0.45 + aimBlend * 0.30;
        const rollStab = 0.42 + aimBlend * 0.32;
        const yawStab = 0.58 + aimBlend * 0.26;
        const counterPitch = -(rootPitch * pitchStab + torsoPitch * 0.42 + dashTuckPos * 0.12);
        const counterYaw =
          -(torsoTwist * yawStab) +
          clamp(turnSmooth * (0.04 * aimDampSway), -0.22, 0.22);
        const counterRoll = -(rootRoll * rollStab + torsoRoll * 0.35);
        hd.rotation.x =
          rest.hdRx +
          counterPitch +
          reloadHeadPitchPos * reloadPriorityMask +
          aimBlend * 0.035 * (1 - reloadWeight * 0.8) -
          breathPos * 0.022 * idleWeight;
        hd.rotation.y = rest.hdRy + counterYaw;
        hd.rotation.z = rest.hdRz + counterRoll + aimBlend * 0.045 * (1 - reloadWeight * 0.8);
      }

      // Optional gear (backpack, quiver, cloak mount): secondary bounce & ADS-dampened sway
      const gr = limbs.gear;
      if (gr && gr.rotation) {
        gr.rotation.x = rest.grRx - bounceVel * 0.035 * aimDampGear + dashTuckPos * 0.16;
        gr.rotation.y = rest.grRy - torsoTwist * 0.25 * aimDampGear;
        gr.rotation.z =
          rest.grRz -
          rollPos * 0.22 * aimDampGear -
          sinStride * 0.035 * strideBlend * aimDampGear;
        if (gr.position) {
          gr.position.y = rest.grPy - bounceVel * 0.012 * aimDampGear;
        }
      }
    }
  }

  return {
    triggerDash,
    triggerThrow,
    triggerReload,
    update,
  };
}
