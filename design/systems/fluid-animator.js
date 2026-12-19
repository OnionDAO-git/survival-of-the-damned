/**
 * Fluid Procedural Character Animation Enhancer
 * Applies smooth spring-damped procedural locomotion physics to any character root group
 * (stride bounce, momentum pitch, turn banking, dash squash-and-stretch, throw anticipation & twist).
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
  let stridePhase = 0;

  // --- Spring-damped orientation state (local radians) ---
  let pitchPos = 0;
  let pitchVel = 0;
  let rollPos = 0;
  let rollVel = 0;

  // --- Dash squash-and-stretch damped spring ---
  let dashSpring = 0;
  let dashVel = 0;
  let dashPitchBoost = 0;

  // --- Throw anticipation & follow-through state ---
  let throwActive = false;
  let throwTimer = 0;
  let throwYawPos = 0;
  let throwYawVel = 0;
  let throwPitchPos = 0;
  let throwPitchVel = 0;
  let throwRollPos = 0;
  let throwRollVel = 0;
  let throwSquash = 0;

  // --- Delta-safe transform tracking (cooperates with external yaw / groundY writers) ---
  let lastCharRoot = null;
  let lastSetPosY = 0;
  let lastAppliedPosY = 0;
  let lastSetYaw = 0;
  let lastAppliedYaw = 0;

  // --- Pure scalar helpers (zero allocations) ---
  function clamp(v, min, max) {
    return v < min ? min : v > max ? max : v;
  }

  function smoothstep(edge0, edge1, x) {
    const u = clamp((x - edge0) / (edge1 - edge0), 0, 1);
    return u * u * (3 - 2 * u);
  }

  function triggerDash() {
    // Impulse into forward elongation; underdamped spring rebounds smoothly
    dashSpring = clamp(dashSpring + 0.35, -0.5, 1.0);
    dashVel = clamp(dashVel + 9.5, -12, 14);
    dashPitchBoost = 0.24;
    pitchVel = clamp(pitchVel + 2.8, -6, 6);
  }

  function triggerThrow() {
    throwActive = true;
    throwTimer = 0;
  }

  function update(charRoot, dt, t, speedRatio, turnRate, isSprinting) {
    if (!charRoot) return;

    const stepDt = dt > 0 ? (dt > MAX_DT ? MAX_DT : dt) : 0;
    if (stepDt === 0) return;

    // Sanitize inputs
    const rawSpeed = Number.isFinite(speedRatio) ? clamp(speedRatio, 0, 1.35) : 0;
    const clampedSpeed = rawSpeed > 1 ? 1 : rawSpeed;
    const rawTurn = Number.isFinite(turnRate) ? clamp(turnRate, -12, 12) : 0;
    const sprinting = Boolean(isSprinting);

    // Detect character swap so delta-safe base tracking resets cleanly
    if (charRoot !== lastCharRoot) {
      lastCharRoot = charRoot;
      lastAppliedPosY = 0;
      lastSetPosY = charRoot.position.y;
      lastAppliedYaw = 0;
      lastSetYaw = charRoot.rotation.y;
    }

    // Ensure YXZ rotation order so pitch leans forward (+Z) and roll banks laterally
    // even when charRoot.rotation.y holds world heading yaw.
    if (charRoot.rotation.order !== 'YXZ') {
      charRoot.rotation.order = 'YXZ';
    }

    // -----------------------------------------------------------------------
    // 1. SMOOTH EXPONENTIAL BLEND: IDLE <-> WALK <-> SPRINT
    // -----------------------------------------------------------------------
    const moveRate = clampedSpeed > moveBlend ? 12.0 : 9.0;
    moveBlend += (clampedSpeed - moveBlend) * (1 - Math.exp(-moveRate * stepDt));
    if (moveBlend < 0.0005 && clampedSpeed === 0) moveBlend = 0;

    const targetSprint = sprinting && clampedSpeed > 0.12 ? 1 : 0;
    sprintBlend += (targetSprint - sprintBlend) * (1 - Math.exp(-8.5 * stepDt));
    if (sprintBlend < 0.0005 && targetSprint === 0) sprintBlend = 0;

    const prevSpeedSmooth = speedSmooth;
    speedSmooth += (clampedSpeed - speedSmooth) * (1 - Math.exp(-11.0 * stepDt));
    const accelImpulse = clamp((clampedSpeed - prevSpeedSmooth) * 0.22, -0.06, 0.09);

    // -----------------------------------------------------------------------
    // 2. RHYTHMIC VERTICAL STRIDE BOUNCE & GAIT MICRO-MOTION
    // -----------------------------------------------------------------------
    // Higher cadence when sprinting, smoothly zero when idle
    const cadence = (9.8 + sprintBlend * 5.6) * (0.35 + 0.65 * moveBlend);
    if (moveBlend > 0.001) {
      stridePhase = (stridePhase + cadence * stepDt) % TWO_PI;
    }

    const sinStride = Math.sin(stridePhase);
    const absSinStride = sinStride < 0 ? -sinStride : sinStride;
    // Shaped arch: crisp grounded plant at 0, buoyant peak mid-stride
    const bounceWave = absSinStride * (0.82 + 0.18 * absSinStride);
    const bounceAmp = (0.095 + sprintBlend * 0.065) * moveBlend;
    const strideBounceY = bounceWave * bounceAmp;

    // Subtle alternating footfall sway (zero when idle)
    const strideRoll = sinStride * (0.026 + sprintBlend * 0.022) * moveBlend;
    const strideYaw = sinStride * (0.03 + sprintBlend * 0.03) * moveBlend;
    const stridePitch = Math.cos(stridePhase * 2) * (0.014 + sprintBlend * 0.016) * moveBlend;

    // -----------------------------------------------------------------------
    // 3. DASH SQUASH-AND-STRETCH SPRING
    // -----------------------------------------------------------------------
    // 2-substep semi-implicit Euler keeps high stiffness unconditionally stable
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

    // -----------------------------------------------------------------------
    // 4. GRENADE THROW ANTICIPATION & FOLLOW-THROUGH TWIST
    // -----------------------------------------------------------------------
    let targetThrowYaw = 0;
    let targetThrowPitch = 0;
    let targetThrowRoll = 0;
    let targetThrowSquash = 0;

    if (throwActive) {
      throwTimer += stepDt;
      if (throwTimer >= THROW_DURATION) {
        throwActive = false;
        throwTimer = 0;
      } else {
        // Phase A (0.00 .. 0.11s): Crisp anticipation wind-up (pull throwing shoulder back)
        // Phase B (0.11 .. 0.24s): Explosive whip forward through release
        // Phase C (0.24 .. 0.44s): Natural follow-through & settle
        if (throwTimer < 0.11) {
          const w = smoothstep(0.0, 0.11, throwTimer);
          targetThrowYaw = -0.44 * w;
          targetThrowPitch = -0.11 * w;
          targetThrowRoll = 0.1 * w;
          targetThrowSquash = -0.07 * w;
        } else if (throwTimer < 0.24) {
          const w = smoothstep(0.11, 0.24, throwTimer);
          targetThrowYaw = -0.44 + 0.98 * w; // whips to +0.54 rad
          targetThrowPitch = -0.11 + 0.32 * w; // lunges to +0.21 rad
          targetThrowRoll = 0.1 - 0.22 * w; // leans to -0.12 rad
          targetThrowSquash = -0.07 + 0.14 * w; // stretches slightly on release (+0.07)
        } else {
          const w = smoothstep(0.24, THROW_DURATION, throwTimer);
          const decay = 1 - w;
          targetThrowYaw = 0.54 * decay;
          targetThrowPitch = 0.21 * decay;
          targetThrowRoll = -0.12 * decay;
          targetThrowSquash = 0.07 * decay;
        }
      }
    }

    // Fast spring tracking for throw offsets so rapid re-triggers stay silky smooth
    const throwK = 360.0;
    const throwC = 32.0;
    for (let i = 0; i < 2; i++) {
      throwYawVel += (throwK * (targetThrowYaw - throwYawPos) - throwC * throwYawVel) * subDt;
      throwYawPos += throwYawVel * subDt;

      throwPitchVel += (throwK * (targetThrowPitch - throwPitchPos) - throwC * throwPitchVel) * subDt;
      throwPitchPos += throwPitchVel * subDt;

      throwRollVel += (throwK * (targetThrowRoll - throwRollPos) - throwC * throwRollVel) * subDt;
      throwRollPos += throwRollVel * subDt;
    }
    throwSquash += (targetThrowSquash - throwSquash) * (1 - Math.exp(-18.0 * stepDt));

    if (!throwActive) {
      if (Math.abs(throwYawPos) < 0.0004 && Math.abs(throwYawVel) < 0.001) {
        throwYawPos = 0;
        throwYawVel = 0;
      }
      if (Math.abs(throwPitchPos) < 0.0004 && Math.abs(throwPitchVel) < 0.001) {
        throwPitchPos = 0;
        throwPitchVel = 0;
      }
      if (Math.abs(throwRollPos) < 0.0004 && Math.abs(throwRollVel) < 0.001) {
        throwRollPos = 0;
        throwRollVel = 0;
      }
      if (Math.abs(throwSquash) < 0.0004) {
        throwSquash = 0;
      }
    }

    // -----------------------------------------------------------------------
    // 5. FORWARD MOMENTUM PITCH & LATERAL TURN BANKING SPRINGS
    // -----------------------------------------------------------------------
    const basePitch = (0.085 + sprintBlend * 0.135) * moveBlend;
    const targetPitch = clamp(basePitch + accelImpulse + dashPitchBoost, -0.18, 0.38);

    const bankGain = (0.065 + sprintBlend * 0.038) * (0.25 + 0.75 * moveBlend);
    const targetRoll = clamp(-rawTurn * bankGain, -0.28, 0.28);

    const orientK = 150.0;
    const orientC = 21.0;
    for (let i = 0; i < 2; i++) {
      pitchVel += (orientK * (targetPitch - pitchPos) - orientC * pitchVel) * subDt;
      pitchPos += pitchVel * subDt;

      rollVel += (orientK * (targetRoll - rollPos) - orientC * rollVel) * subDt;
      rollPos += rollVel * subDt;
    }

    // -----------------------------------------------------------------------
    // 6. APPLY TRANSFORMS TO charRoot (DELTA-SAFE, ZERO ALLOCATIONS)
    // -----------------------------------------------------------------------
    // Vertical stride bounce (preserves externally driven ground Y if present)
    const curPosY = charRoot.position.y;
    const basePosY =
      Math.abs(curPosY - lastSetPosY) <= 1e-5 ? curPosY - lastAppliedPosY : curPosY;
    const nextPosY = basePosY + strideBounceY;
    charRoot.position.y = nextPosY;
    lastSetPosY = nextPosY;
    lastAppliedPosY = strideBounceY;

    // Yaw twist (preserves externally driven heading yaw if present)
    const curYaw = charRoot.rotation.y;
    const baseYaw =
      Math.abs(curYaw - lastSetYaw) <= 1e-5 ? curYaw - lastAppliedYaw : curYaw;
    const totalYawOffset = strideYaw + throwYawPos;
    const nextYaw = baseYaw + totalYawOffset;
    charRoot.rotation.y = nextYaw;
    lastSetYaw = nextYaw;
    lastAppliedYaw = totalYawOffset;

    // Forward pitch & lateral bank
    charRoot.rotation.x = pitchPos + stridePitch + throwPitchPos;
    charRoot.rotation.z = rollPos + strideRoll + throwRollPos;

    // Volume-preserving squash-and-stretch (dash elongation along +Z + throw pop along +Y)
    const dashClamped = clamp(dashSpring, -0.45, 0.95);
    const sx = clamp(1 - dashClamped * 0.11 - throwSquash * 0.45, 0.8, 1.24);
    const sy = clamp(1 - dashClamped * 0.13 + throwSquash, 0.78, 1.24);
    const sz = clamp(1 + dashClamped * 0.25 - throwSquash * 0.45, 0.8, 1.32);
    charRoot.scale.set(sx, sy, sz);
  }

  return {
    triggerDash,
    triggerThrow,
    update,
  };
}
