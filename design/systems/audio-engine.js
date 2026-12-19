// Procedural WebAudio sound engine for Survival of the Damned.
// Zero external dependencies; lazy-initialized on first user gesture via unlock().
// Hardened with per-source onended disconnect cleanup, soft active-voice cap,
// per-event cooldown guards, and click-free exponential/linear gain envelopes.

const MIN_EXP_VALUE = 0.0001;
const SOFT_VOICE_CAP = 18;
const HARD_VOICE_CAP = 28;

const EVENT_COOLDOWNS = {
  footstep: 0.095,
  dash: 0.08,
  throw: 0.06,
  explosion: 0.055,
  pickup: 0.05,
  hit: 0.045,
};

const BIOME_FOOTSTEP_PROFILES = {
  loop: {
    // Soft urban tap
    filterFreq: 1850,
    filterQ: 2.0,
    duration: 0.04,
    thumpStart: 138,
    thumpEnd: 76,
    noiseWeight: 0.78,
    thumpWeight: 0.22,
    usePink: false,
  },
  forest: {
    // Muted turf brush
    filterFreq: 980,
    filterQ: 1.15,
    duration: 0.05,
    thumpStart: 98,
    thumpEnd: 58,
    noiseWeight: 0.74,
    thumpWeight: 0.26,
    usePink: true,
  },
  snow: {
    // Soft powdery hush
    filterFreq: 2350,
    filterQ: 0.95,
    duration: 0.052,
    thumpStart: 88,
    thumpEnd: 54,
    noiseWeight: 0.86,
    thumpWeight: 0.14,
    usePink: true,
  },
  desert: {
    // Fine sand whisper
    filterFreq: 2850,
    filterQ: 1.25,
    duration: 0.046,
    thumpStart: 94,
    thumpEnd: 56,
    noiseWeight: 0.84,
    thumpWeight: 0.16,
    usePink: false,
  },
  wasteland: {
    // Dry grit
    filterFreq: 1480,
    filterQ: 1.65,
    duration: 0.044,
    thumpStart: 118,
    thumpEnd: 68,
    noiseWeight: 0.76,
    thumpWeight: 0.24,
    usePink: false,
  },
};

const RARITY_CHIMES = {
  common: {
    notes: [523.25, 783.99], // C5, G5
    step: 0.055,
    decay: 0.15,
    gain: 0.085,
    type: 'triangle',
    shimmer: false,
  },
  uncommon: {
    notes: [587.33, 880.0], // D5, A5
    step: 0.055,
    decay: 0.18,
    gain: 0.095,
    type: 'triangle',
    shimmer: false,
  },
  rare: {
    notes: [659.25, 830.61, 987.77], // E5, G#5, B5
    step: 0.055,
    decay: 0.22,
    gain: 0.105,
    type: 'triangle',
    shimmer: true,
  },
  epic: {
    notes: [739.99, 932.33, 1108.73, 1479.98], // F#5, A#5, C#6, F#6
    step: 0.052,
    decay: 0.28,
    gain: 0.11,
    type: 'sine',
    shimmer: true,
  },
  legendary: {
    notes: [783.99, 987.77, 1174.66, 1479.98, 1567.98], // G5, B5, D6, F#6, G6
    step: 0.052,
    decay: 0.38,
    gain: 0.115,
    type: 'sine',
    shimmer: true,
  },
};

function clamp(value, min, max) {
  return value < min ? min : value > max ? max : value;
}

function randRange(min, max) {
  return min + Math.random() * (max - min);
}

function safeExp(value) {
  return Number.isFinite(value) && value > MIN_EXP_VALUE ? value : MIN_EXP_VALUE;
}

function safeDisconnect(node) {
  if (!node || typeof node.disconnect !== 'function') return;
  try {
    node.disconnect();
  } catch (_) {
    // Already disconnected or unsupported.
  }
}

function safeStop(source) {
  if (!source || typeof source.stop !== 'function') return;
  try {
    source.stop();
  } catch (_) {
    // Already stopped or never started.
  }
}

function createWhiteNoiseBuffer(ctx, durationSeconds) {
  const sampleRate = ctx.sampleRate || 44100;
  const length = Math.max(1, Math.floor(sampleRate * durationSeconds));
  const buffer = ctx.createBuffer(1, length, sampleRate);
  const data = buffer.getChannelData(0);
  for (let i = 0; i < length; i++) {
    data[i] = Math.random() * 2 - 1;
  }
  return buffer;
}

function createPinkNoiseBuffer(ctx, durationSeconds) {
  const sampleRate = ctx.sampleRate || 44100;
  const length = Math.max(1, Math.floor(sampleRate * durationSeconds));
  const buffer = ctx.createBuffer(1, length, sampleRate);
  const data = buffer.getChannelData(0);

  let b0 = 0;
  let b1 = 0;
  let b2 = 0;
  let peak = 0.001;

  for (let i = 0; i < length; i++) {
    const white = Math.random() * 2 - 1;
    b0 = 0.99765 * b0 + white * 0.099046;
    b1 = 0.96300 * b1 + white * 0.2965164;
    b2 = 0.57000 * b2 + white * 1.0526913;
    const sample = b0 + b1 + b2 + white * 0.1848;
    data[i] = sample;
    const abs = Math.abs(sample);
    if (abs > peak) peak = abs;
  }

  const invPeak = 1 / peak;
  for (let i = 0; i < length; i++) {
    data[i] *= invPeak;
  }
  return buffer;
}

export function createAudioEngine() {
  let ctx = null;
  let masterGain = null;
  let limiter = null;
  let whiteNoiseBuffer = null;
  let pinkNoiseBuffer = null;
  let muted = false;
  let stepParity = 0;
  let activeVoices = 0;
  let maxFreq = 18000;

  const lastTriggerTime = {
    footstep: -1,
    dash: -1,
    throw: -1,
    explosion: -1,
    pickup: -1,
    hit: -1,
  };

  function safeFreq(freq) {
    const val = Number.isFinite(freq) ? freq : 440;
    return clamp(val, 20, maxFreq);
  }

  function ensureContext() {
    if (ctx) return ctx;

    const AudioCtx =
      (typeof globalThis !== 'undefined' && (globalThis.AudioContext || globalThis.webkitAudioContext)) ||
      (typeof window !== 'undefined' && (window.AudioContext || window.webkitAudioContext));
    if (!AudioCtx) return null;

    try {
      ctx = new AudioCtx();
      maxFreq = Math.min(18000, Math.max(4000, (ctx.sampleRate || 44100) * 0.45));

      masterGain = ctx.createGain();
      masterGain.gain.value = muted ? 0 : 1;

      if (typeof ctx.createDynamicsCompressor === 'function') {
        limiter = ctx.createDynamicsCompressor();
        limiter.threshold.value = -10;
        limiter.knee.value = 14;
        limiter.ratio.value = 8;
        limiter.attack.value = 0.002;
        limiter.release.value = 0.12;
        masterGain.connect(limiter);
        limiter.connect(ctx.destination);
      } else {
        masterGain.connect(ctx.destination);
      }

      whiteNoiseBuffer = createWhiteNoiseBuffer(ctx, 1.5);
      pinkNoiseBuffer = createPinkNoiseBuffer(ctx, 1.5);
      return ctx;
    } catch (_) {
      ctx = null;
      masterGain = null;
      limiter = null;
      return null;
    }
  }

  function isReady() {
    return Boolean(ctx && masterGain && !muted && ctx.state === 'running');
  }

  // Soft active-voice cap + per-event cooldown guard.
  // Returns gain multiplier in (0, 1] when allowed, or 0 when throttled/dropped.
  // priority: 0 = footstep, 1 = dash/throw/hit, 2 = explosion/pickup
  function acquireVoiceBudget(kind, now, priority = 1) {
    const cooldown = EVENT_COOLDOWNS[kind] || 0;
    const prev = lastTriggerTime[kind];
    if (prev >= 0 && now >= prev && now - prev < cooldown) {
      return 0;
    }

    if (priority === 0 && activeVoices >= SOFT_VOICE_CAP + 4) {
      return 0;
    }
    if (priority <= 1 && activeVoices >= HARD_VOICE_CAP) {
      return 0;
    }
    if (activeVoices >= HARD_VOICE_CAP + 4) {
      return 0;
    }

    lastTriggerTime[kind] = now;

    if (activeVoices <= SOFT_VOICE_CAP) {
      return 1;
    }
    const over = activeVoices - SOFT_VOICE_CAP;
    const span = Math.max(1, HARD_VOICE_CAP - SOFT_VOICE_CAP + 4);
    return clamp(1 - (over / span) * 0.62, 0.38, 1);
  }

  // Apply click-free ADSR-like one-shot envelope ending cleanly at 0 before stop().
  function applyOneShotEnvelope(gainParam, start, attackSec, peakGain, releaseEnd) {
    const safePeak = safeExp(peakGain);
    const attackEnd = Math.max(start + 0.002, Math.min(start + attackSec, releaseEnd - 0.004));
    const decayEnd = Math.max(attackEnd + 0.004, releaseEnd);
    gainParam.setValueAtTime(MIN_EXP_VALUE, start);
    gainParam.linearRampToValueAtTime(safePeak, attackEnd);
    gainParam.exponentialRampToValueAtTime(MIN_EXP_VALUE, decayEnd);
    gainParam.linearRampToValueAtTime(0, decayEnd + 0.004);
    return decayEnd + 0.008;
  }

  // Tracks every source + downstream node chain for a single SFX event so that:
  // 1) Each OscillatorNode / AudioBufferSourceNode disconnects itself and its
  //    downstream BiquadFilterNode / GainNode immediately on its own onended.
  // 2) Shared buses (e.g. stepBus) disconnect once all feeding sources end.
  // 3) Fallback timer guarantees zero memory/voice leaks even if onended never fires.
  // 4) abort() cleans up all partially built nodes if an error occurs mid-setup.
  function createVoiceSession(sharedNodes = []) {
    const branches = [];
    const shared = sharedNodes.slice();
    let pendingSources = 0;
    let sharedCleaned = false;
    let fallbackTimer = null;

    function cleanupShared() {
      if (sharedCleaned) return;
      sharedCleaned = true;
      if (fallbackTimer !== null) {
        clearTimeout(fallbackTimer);
        fallbackTimer = null;
      }
      for (let i = 0; i < shared.length; i++) {
        safeDisconnect(shared[i]);
      }
      shared.length = 0;
    }

    function finalizeBranch(branch) {
      if (branch.cleaned) return;
      branch.cleaned = true;
      if (branch.source) {
        try {
          branch.source.onended = null;
        } catch (_) {
          // Ignore on already-released nodes.
        }
        safeDisconnect(branch.source);
      }
      for (let i = 0; i < branch.nodes.length; i++) {
        safeDisconnect(branch.nodes[i]);
      }
      branch.nodes.length = 0;
      if (branch.counted) {
        branch.counted = false;
        activeVoices = Math.max(0, activeVoices - 1);
      }
      pendingSources = Math.max(0, pendingSources - 1);
      if (pendingSources === 0) {
        cleanupShared();
      }
    }

    function registerSource(source, branchNodes) {
      const branch = {
        source,
        nodes: branchNodes,
        cleaned: false,
        counted: true,
      };
      branches.push(branch);
      pendingSources += 1;
      activeVoices += 1;
      source.onended = () => finalizeBranch(branch);
      return branch;
    }

    function armFallback(maxDurationSeconds) {
      if (pendingSources === 0) {
        cleanupShared();
        return;
      }
      const timeoutMs = Math.max(80, Math.ceil((maxDurationSeconds + 0.18) * 1000));
      fallbackTimer = setTimeout(() => {
        fallbackTimer = null;
        for (let i = 0; i < branches.length; i++) {
          finalizeBranch(branches[i]);
        }
        cleanupShared();
      }, timeoutMs);
      if (fallbackTimer && typeof fallbackTimer.unref === 'function') {
        fallbackTimer.unref();
      }
    }

    function abort() {
      if (fallbackTimer !== null) {
        clearTimeout(fallbackTimer);
        fallbackTimer = null;
      }
      for (let i = 0; i < branches.length; i++) {
        safeStop(branches[i].source);
        finalizeBranch(branches[i]);
      }
      cleanupShared();
    }

    return {
      registerSource,
      armFallback,
      abort,
    };
  }

  function createNoiseSource(usePink) {
    const buffer = usePink ? pinkNoiseBuffer : whiteNoiseBuffer;
    const src = ctx.createBufferSource();
    src.buffer = buffer;
    src.loop = true;
    const offset = Math.random() * Math.max(0.01, buffer.duration - 0.1);
    return { src, offset };
  }

  function unlock() {
    const audioCtx = ensureContext();
    if (!audioCtx) return false;

    try {
      if (audioCtx.state === 'suspended' && typeof audioCtx.resume === 'function') {
        const maybePromise = audioCtx.resume();
        if (maybePromise && typeof maybePromise.catch === 'function') {
          maybePromise.catch(() => {});
        }
      }
      return true;
    } catch (_) {
      return false;
    }
  }

  function setMuted(nextMuted) {
    muted = Boolean(nextMuted);
    if (ctx && masterGain) {
      try {
        const now = ctx.currentTime;
        const current = clamp(masterGain.gain.value, 0, 1);
        masterGain.gain.cancelScheduledValues(now);
        masterGain.gain.setValueAtTime(current, now);
        masterGain.gain.linearRampToValueAtTime(muted ? 0 : 1, now + 0.025);
      } catch (_) {
        masterGain.gain.value = muted ? 0 : 1;
      }
    }
  }

  function isMuted() {
    return muted;
  }

  function getActiveVoiceCount() {
    return activeVoices;
  }

  function playFootstep(biome = 'loop', isSprinting = false) {
    if (!isReady()) return;

    let session = null;
    try {
      const now = ctx.currentTime;
      const gainScale = acquireVoiceBudget('footstep', now, 0);
      if (gainScale <= 0) return;

      const key = String(biome || 'loop').toLowerCase();
      const profile = BIOME_FOOTSTEP_PROFILES[key] || BIOME_FOOTSTEP_PROFILES.loop;
      const sprinting = Boolean(isSprinting);

      // Subtle left/right alternating inflection so consecutive steps glide naturally.
      stepParity = 1 - stepParity;
      const parityFactor = stepParity === 0 ? 0.97 : 1.03;

      // Sprinting: shorter, tighter burst (35-44ms), higher bandpass cutoff, lighter gain.
      // Walking: soft crisp burst (40-55ms), subtle low thump, gain strictly <= 0.06.
      const baseDur = sprinting ? profile.duration * 0.8 : profile.duration;
      const duration = clamp(baseDur * randRange(0.94, 1.06), 0.035, sprinting ? 0.044 : 0.055);

      const peakGain = (sprinting ? randRange(0.032, 0.042) : randRange(0.042, 0.055)) * gainScale;

      const pitchJitter = sprinting
        ? randRange(0.92, 1.1) * parityFactor
        : randRange(0.95, 1.05) * parityFactor;

      const cutoffMultiplier = sprinting ? 1.22 : 1.0;
      const filterFreq = safeFreq(clamp(profile.filterFreq * cutoffMultiplier * pitchJitter, 420, 6800));

      // Reduce low-end thump further when sprinting so rapid steps never thud.
      const thumpWeight = sprinting ? profile.thumpWeight * 0.52 : profile.thumpWeight;
      const noiseWeight = clamp(1 - thumpWeight, 0.65, 0.94);

      // Dedicated step bus guarantees combined output never exceeds the target peak gain.
      const stepBus = ctx.createGain();
      stepBus.gain.setValueAtTime(safeExp(peakGain), now);
      stepBus.connect(masterGain);

      session = createVoiceSession([stepBus]);

      // Layer 1: Gentle bandpass-filtered short noise burst (35-55ms).
      const { src: noiseSrc, offset } = createNoiseSource(profile.usePink);
      const bandpass = ctx.createBiquadFilter();
      bandpass.type = 'bandpass';
      bandpass.frequency.setValueAtTime(filterFreq, now);
      bandpass.Q.setValueAtTime(sprinting ? profile.filterQ * 1.08 : profile.filterQ, now);

      const noiseGain = ctx.createGain();
      const noiseStop = applyOneShotEnvelope(
        noiseGain.gain,
        now,
        sprinting ? 0.0035 : 0.005,
        noiseWeight,
        now + duration
      );

      noiseSrc.connect(bandpass);
      bandpass.connect(noiseGain);
      noiseGain.connect(stepBus);
      session.registerSource(noiseSrc, [bandpass, noiseGain]);

      // Layer 2: Very soft low-end thump (skipped under heavy voice pressure to save CPU).
      let thumpOsc = null;
      let thumpStop = noiseStop;
      if (activeVoices < SOFT_VOICE_CAP) {
        thumpOsc = ctx.createOscillator();
        thumpOsc.type = 'sine';
        const thumpDur = Math.min(duration * 0.85, sprinting ? 0.032 : 0.044);
        const thumpStart = safeFreq(profile.thumpStart * (sprinting ? 1.12 : 1.0) * pitchJitter);
        const thumpEnd = safeFreq(Math.max(35, profile.thumpEnd * (sprinting ? 1.08 : 1.0)));
        thumpOsc.frequency.setValueAtTime(thumpStart, now);
        thumpOsc.frequency.exponentialRampToValueAtTime(thumpEnd, now + thumpDur);

        const thumpGain = ctx.createGain();
        thumpStop = applyOneShotEnvelope(thumpGain.gain, now, 0.004, thumpWeight, now + thumpDur);

        thumpOsc.connect(thumpGain);
        thumpGain.connect(stepBus);
        session.registerSource(thumpOsc, [thumpGain]);
      }

      session.armFallback(Math.max(noiseStop, thumpStop) - now);
      noiseSrc.start(now, offset);
      noiseSrc.stop(noiseStop);
      if (thumpOsc) {
        thumpOsc.start(now);
        thumpOsc.stop(thumpStop);
      }
    } catch (_) {
      if (session) session.abort();
    }
  }

  function playDash() {
    if (!isReady()) return;

    let session = null;
    try {
      const now = ctx.currentTime;
      const gainScale = acquireVoiceBudget('dash', now, 1);
      if (gainScale <= 0) return;

      const duration = 0.21;
      session = createVoiceSession();

      // Layer 1: Aerodynamic swept bandpass noise whoosh.
      const { src: noiseSrc, offset } = createNoiseSource(true);
      const filter = ctx.createBiquadFilter();
      filter.type = 'bandpass';
      filter.Q.setValueAtTime(1.55, now);
      filter.frequency.setValueAtTime(safeFreq(380), now);
      filter.frequency.exponentialRampToValueAtTime(safeFreq(1750), now + 0.055);
      filter.frequency.exponentialRampToValueAtTime(safeFreq(620), now + duration);

      const noiseGain = ctx.createGain();
      const noiseStop = applyOneShotEnvelope(
        noiseGain.gain,
        now,
        0.024,
        0.15 * gainScale,
        now + duration
      );

      noiseSrc.connect(filter);
      filter.connect(noiseGain);
      noiseGain.connect(masterGain);
      session.registerSource(noiseSrc, [filter, noiseGain]);

      // Layer 2: Subtle kinetic pitch glide.
      const osc = ctx.createOscillator();
      osc.type = 'triangle';
      const oscDur = 0.13;
      osc.frequency.setValueAtTime(safeFreq(240), now);
      osc.frequency.exponentialRampToValueAtTime(safeFreq(520), now + 0.045);
      osc.frequency.exponentialRampToValueAtTime(safeFreq(170), now + oscDur);

      const oscGain = ctx.createGain();
      const oscStop = applyOneShotEnvelope(
        oscGain.gain,
        now,
        0.015,
        0.05 * gainScale,
        now + oscDur
      );

      osc.connect(oscGain);
      oscGain.connect(masterGain);
      session.registerSource(osc, [oscGain]);

      session.armFallback(Math.max(noiseStop, oscStop) - now);
      noiseSrc.start(now, offset);
      noiseSrc.stop(noiseStop);
      osc.start(now);
      osc.stop(oscStop);
    } catch (_) {
      if (session) session.abort();
    }
  }

  function playThrow() {
    if (!isReady()) return;

    let session = null;
    try {
      const now = ctx.currentTime;
      const gainScale = acquireVoiceBudget('throw', now, 1);
      if (gainScale <= 0) return;

      const duration = 0.115;
      session = createVoiceSession();

      // Layer 1: Crisp whip-air release burst.
      const { src: noiseSrc, offset } = createNoiseSource(false);
      const filter = ctx.createBiquadFilter();
      filter.type = 'bandpass';
      filter.Q.setValueAtTime(2.1, now);
      filter.frequency.setValueAtTime(safeFreq(880 * randRange(0.94, 1.06)), now);
      filter.frequency.exponentialRampToValueAtTime(safeFreq(2650), now + duration * 0.85);

      const noiseGain = ctx.createGain();
      const noiseStop = applyOneShotEnvelope(
        noiseGain.gain,
        now,
        0.014,
        0.11 * gainScale,
        now + duration
      );

      noiseSrc.connect(filter);
      filter.connect(noiseGain);
      noiseGain.connect(masterGain);
      session.registerSource(noiseSrc, [filter, noiseGain]);

      // Layer 2: Short tactile flick transient.
      const osc = ctx.createOscillator();
      osc.type = 'triangle';
      const oscDur = 0.075;
      osc.frequency.setValueAtTime(safeFreq(410 * randRange(0.95, 1.05)), now);
      osc.frequency.exponentialRampToValueAtTime(safeFreq(165), now + oscDur);

      const oscGain = ctx.createGain();
      const oscStop = applyOneShotEnvelope(
        oscGain.gain,
        now,
        0.008,
        0.06 * gainScale,
        now + oscDur
      );

      osc.connect(oscGain);
      oscGain.connect(masterGain);
      session.registerSource(osc, [oscGain]);

      session.armFallback(Math.max(noiseStop, oscStop) - now);
      noiseSrc.start(now, offset);
      noiseSrc.stop(noiseStop);
      osc.start(now);
      osc.stop(oscStop);
    } catch (_) {
      if (session) session.abort();
    }
  }

  function playExplosion(type = 'frag') {
    if (!isReady()) return;

    let session = null;
    try {
      const now = ctx.currentTime;
      const gainScale = acquireVoiceBudget('explosion', now, 2);
      if (gainScale <= 0) return;

      // Support numeric intensity arguments (e.g. mob death calls from pve-combat.js).
      let kind = 'frag';
      let levelScale = gainScale;
      if (typeof type === 'number' && Number.isFinite(type)) {
        kind = type < 0.75 ? 'small' : 'frag';
        levelScale *= clamp(type, 0.35, 1.15);
      } else {
        kind = String(type || 'frag').toLowerCase();
      }

      const underPressure = activeVoices >= SOFT_VOICE_CAP;
      session = createVoiceSession();

      if (kind === 'flashbang' || kind === 'flash' || kind === 'stun') {
        const duration = 0.28;

        // Sharp concussive air snap.
        const { src: noiseSrc, offset } = createNoiseSource(false);
        const bp = ctx.createBiquadFilter();
        bp.type = 'bandpass';
        bp.Q.setValueAtTime(1.3, now);
        bp.frequency.setValueAtTime(safeFreq(3800), now);
        bp.frequency.exponentialRampToValueAtTime(safeFreq(950), now + duration);

        const noiseGain = ctx.createGain();
        const noiseStop = applyOneShotEnvelope(
          noiseGain.gain,
          now,
          0.004,
          0.19 * levelScale,
          now + duration
        );

        noiseSrc.connect(bp);
        bp.connect(noiseGain);
        noiseGain.connect(masterGain);
        session.registerSource(noiseSrc, [bp, noiseGain]);

        // Tight pressure punch.
        const pop = ctx.createOscillator();
        pop.type = 'sine';
        pop.frequency.setValueAtTime(safeFreq(220), now);
        pop.frequency.exponentialRampToValueAtTime(safeFreq(52), now + 0.14);

        const popGain = ctx.createGain();
        const popStop = applyOneShotEnvelope(
          popGain.gain,
          now,
          0.003,
          0.18 * levelScale,
          now + 0.14
        );

        pop.connect(popGain);
        popGain.connect(masterGain);
        session.registerSource(pop, [popGain]);

        // Subtle high shimmer (gentle, non-piercing flash cue).
        let ring = null;
        let ringStop = noiseStop;
        if (!underPressure) {
          ring = ctx.createOscillator();
          ring.type = 'sine';
          ring.frequency.setValueAtTime(safeFreq(2450), now);
          ring.frequency.exponentialRampToValueAtTime(safeFreq(1850), now + 0.24);

          const ringGain = ctx.createGain();
          ringStop = applyOneShotEnvelope(
            ringGain.gain,
            now,
            0.006,
            0.032 * levelScale,
            now + 0.24
          );

          ring.connect(ringGain);
          ringGain.connect(masterGain);
          session.registerSource(ring, [ringGain]);
        }

        session.armFallback(Math.max(noiseStop, popStop, ringStop) - now);
        noiseSrc.start(now, offset);
        noiseSrc.stop(noiseStop);
        pop.start(now);
        pop.stop(popStop);
        if (ring) {
          ring.start(now);
          ring.stop(ringStop);
        }
        return;
      }

      if (kind === 'emp' || kind === 'electric' || kind === 'shock') {
        const duration = 0.36;

        // Resonant electric zap sweep.
        const osc = ctx.createOscillator();
        osc.type = 'sawtooth';
        osc.frequency.setValueAtTime(safeFreq(860), now);
        osc.frequency.exponentialRampToValueAtTime(safeFreq(58), now + duration * 0.9);

        const oscFilter = ctx.createBiquadFilter();
        oscFilter.type = 'lowpass';
        oscFilter.Q.setValueAtTime(4.5, now);
        oscFilter.frequency.setValueAtTime(safeFreq(2800), now);
        oscFilter.frequency.exponentialRampToValueAtTime(safeFreq(220), now + duration);

        const oscGain = ctx.createGain();
        const oscStop = applyOneShotEnvelope(
          oscGain.gain,
          now,
          0.008,
          0.16 * levelScale,
          now + duration
        );

        osc.connect(oscFilter);
        oscFilter.connect(oscGain);
        oscGain.connect(masterGain);
        session.registerSource(osc, [oscFilter, oscGain]);

        // High-frequency crackle burst.
        const { src: noiseSrc, offset } = createNoiseSource(false);
        const bp = ctx.createBiquadFilter();
        bp.type = 'bandpass';
        bp.Q.setValueAtTime(3.2, now);
        bp.frequency.setValueAtTime(safeFreq(3400), now);
        bp.frequency.exponentialRampToValueAtTime(safeFreq(520), now + duration);

        const noiseGain = ctx.createGain();
        const noiseStop = applyOneShotEnvelope(
          noiseGain.gain,
          now,
          0.01,
          0.14 * levelScale,
          now + duration
        );

        noiseSrc.connect(bp);
        bp.connect(noiseGain);
        noiseGain.connect(masterGain);
        session.registerSource(noiseSrc, [bp, noiseGain]);

        session.armFallback(Math.max(oscStop, noiseStop) - now);
        osc.start(now);
        osc.stop(oscStop);
        noiseSrc.start(now, offset);
        noiseSrc.stop(noiseStop);
        return;
      }

      if (kind === 'frost' || kind === 'cryo' || kind === 'ice') {
        const duration = 0.34;
        let maxStop = now + duration;

        // Crystalline highpass burst.
        const { src: noiseSrc, offset } = createNoiseSource(false);
        const hp = ctx.createBiquadFilter();
        hp.type = 'bandpass';
        hp.Q.setValueAtTime(1.4, now);
        hp.frequency.setValueAtTime(safeFreq(3600), now);
        hp.frequency.exponentialRampToValueAtTime(safeFreq(1150), now + duration);

        const noiseGain = ctx.createGain();
        const noiseStop = applyOneShotEnvelope(
          noiseGain.gain,
          now,
          0.006,
          0.16 * levelScale,
          now + duration
        );
        if (noiseStop > maxStop) maxStop = noiseStop;

        noiseSrc.connect(hp);
        hp.connect(noiseGain);
        noiseGain.connect(masterGain);
        session.registerSource(noiseSrc, [hp, noiseGain]);

        // Shimmering ice-shard harmonics (each tracked independently on its own onended).
        const freqs = underPressure ? [1920] : [1920, 2860, 3980];
        const scheduledChimes = [];
        for (let i = 0; i < freqs.length; i++) {
          const chime = ctx.createOscillator();
          chime.type = 'sine';
          chime.frequency.setValueAtTime(safeFreq(freqs[i] * randRange(0.97, 1.03)), now);

          const chimeGain = ctx.createGain();
          const chimeStop = applyOneShotEnvelope(
            chimeGain.gain,
            now,
            0.005,
            (0.045 / (i + 1)) * levelScale,
            now + 0.18 + i * 0.04
          );
          if (chimeStop > maxStop) maxStop = chimeStop;

          chime.connect(chimeGain);
          chimeGain.connect(masterGain);
          session.registerSource(chime, [chimeGain]);
          scheduledChimes.push({ osc: chime, stopAt: chimeStop });
        }

        // Tight sub thump.
        const sub = ctx.createOscillator();
        sub.type = 'sine';
        sub.frequency.setValueAtTime(safeFreq(110), now);
        sub.frequency.exponentialRampToValueAtTime(safeFreq(38), now + 0.18);

        const subGain = ctx.createGain();
        const subStop = applyOneShotEnvelope(
          subGain.gain,
          now,
          0.005,
          0.16 * levelScale,
          now + 0.18
        );
        if (subStop > maxStop) maxStop = subStop;

        sub.connect(subGain);
        subGain.connect(masterGain);
        session.registerSource(sub, [subGain]);

        session.armFallback(maxStop - now);
        noiseSrc.start(now, offset);
        noiseSrc.stop(noiseStop);
        sub.start(now);
        sub.stop(subStop);
        for (let i = 0; i < scheduledChimes.length; i++) {
          scheduledChimes[i].osc.start(now);
          scheduledChimes[i].osc.stop(scheduledChimes[i].stopAt);
        }
        return;
      }

      if (kind === 'fire' || kind === 'incendiary' || kind === 'molotov' || kind === 'plasma') {
        const duration = 0.52;

        // Blooming thermal roar.
        const { src: noiseSrc, offset } = createNoiseSource(true);
        const filter = ctx.createBiquadFilter();
        filter.type = 'bandpass';
        filter.Q.setValueAtTime(0.9, now);
        filter.frequency.setValueAtTime(safeFreq(920), now);
        filter.frequency.exponentialRampToValueAtTime(safeFreq(240), now + duration);

        const noiseGain = ctx.createGain();
        const noiseStop = applyOneShotEnvelope(
          noiseGain.gain,
          now,
          0.035,
          0.22 * levelScale,
          now + duration
        );

        noiseSrc.connect(filter);
        filter.connect(noiseGain);
        noiseGain.connect(masterGain);
        session.registerSource(noiseSrc, [filter, noiseGain]);

        // Warm sub bloom.
        const sub = ctx.createOscillator();
        sub.type = 'sine';
        sub.frequency.setValueAtTime(safeFreq(95), now);
        sub.frequency.exponentialRampToValueAtTime(safeFreq(34), now + 0.3);

        const subGain = ctx.createGain();
        const subStop = applyOneShotEnvelope(
          subGain.gain,
          now,
          0.015,
          0.18 * levelScale,
          now + 0.3
        );

        sub.connect(subGain);
        subGain.connect(masterGain);
        session.registerSource(sub, [subGain]);

        session.armFallback(Math.max(noiseStop, subStop) - now);
        noiseSrc.start(now, offset);
        noiseSrc.stop(noiseStop);
        sub.start(now);
        sub.stop(subStop);
        return;
      }

      if (kind === 'gas' || kind === 'smoke' || kind === 'toxic' || kind === 'acid') {
        const duration = 0.48;

        // Pressurized hiss release.
        const { src: noiseSrc, offset } = createNoiseSource(false);
        const bp = ctx.createBiquadFilter();
        bp.type = 'bandpass';
        bp.Q.setValueAtTime(1.2, now);
        bp.frequency.setValueAtTime(safeFreq(1850), now);
        bp.frequency.exponentialRampToValueAtTime(safeFreq(640), now + duration);

        const noiseGain = ctx.createGain();
        const noiseStop = applyOneShotEnvelope(
          noiseGain.gain,
          now,
          0.02,
          0.15 * levelScale,
          now + duration
        );

        noiseSrc.connect(bp);
        bp.connect(noiseGain);
        noiseGain.connect(masterGain);
        session.registerSource(noiseSrc, [bp, noiseGain]);

        // Canister pop.
        const pop = ctx.createOscillator();
        pop.type = 'triangle';
        pop.frequency.setValueAtTime(safeFreq(190), now);
        pop.frequency.exponentialRampToValueAtTime(safeFreq(55), now + 0.09);

        const popGain = ctx.createGain();
        const popStop = applyOneShotEnvelope(
          popGain.gain,
          now,
          0.004,
          0.13 * levelScale,
          now + 0.09
        );

        pop.connect(popGain);
        popGain.connect(masterGain);
        session.registerSource(pop, [popGain]);

        session.armFallback(Math.max(noiseStop, popStop) - now);
        noiseSrc.start(now, offset);
        noiseSrc.stop(noiseStop);
        pop.start(now);
        pop.stop(popStop);
        return;
      }

      // Default / 'frag' / 'grenade' / 'small'
      const isSmall = kind === 'small' || kind === 'mini';
      const duration = isSmall ? 0.28 : 0.44;
      const bodyGainLevel = (isSmall ? 0.17 : 0.24) * levelScale;
      const subGainLevel = (isSmall ? 0.18 : 0.26) * levelScale;

      // Sub-bass punch drop.
      const sub = ctx.createOscillator();
      sub.type = 'sine';
      const subDur = isSmall ? 0.2 : 0.34;
      sub.frequency.setValueAtTime(safeFreq(isSmall ? 130 : 115), now);
      sub.frequency.exponentialRampToValueAtTime(safeFreq(28), now + subDur);

      const subGain = ctx.createGain();
      const subStop = applyOneShotEnvelope(subGain.gain, now, 0.006, subGainLevel, now + subDur);

      sub.connect(subGain);
      subGain.connect(masterGain);
      session.registerSource(sub, [subGain]);

      // Swept lowpass noise roar.
      const { src: noiseSrc, offset } = createNoiseSource(true);
      const lowpass = ctx.createBiquadFilter();
      lowpass.type = 'lowpass';
      lowpass.Q.setValueAtTime(0.85, now);
      lowpass.frequency.setValueAtTime(safeFreq(isSmall ? 1600 : 1350), now);
      lowpass.frequency.exponentialRampToValueAtTime(safeFreq(160), now + duration);

      const noiseGain = ctx.createGain();
      const noiseStop = applyOneShotEnvelope(
        noiseGain.gain,
        now,
        0.008,
        bodyGainLevel,
        now + duration
      );

      noiseSrc.connect(lowpass);
      lowpass.connect(noiseGain);
      noiseGain.connect(masterGain);
      session.registerSource(noiseSrc, [lowpass, noiseGain]);

      // Brief crisp crack transient (skipped under high voice pressure).
      let crackSrc = null;
      let crackOffset = 0;
      let crackStop = noiseStop;
      if (!underPressure) {
        const crackNoise = createNoiseSource(false);
        crackSrc = crackNoise.src;
        crackOffset = crackNoise.offset;

        const crackFilter = ctx.createBiquadFilter();
        crackFilter.type = 'bandpass';
        crackFilter.Q.setValueAtTime(1.5, now);
        crackFilter.frequency.setValueAtTime(safeFreq(2400), now);

        const crackGain = ctx.createGain();
        crackStop = applyOneShotEnvelope(
          crackGain.gain,
          now,
          0.003,
          (isSmall ? 0.1 : 0.14) * levelScale,
          now + 0.048
        );

        crackSrc.connect(crackFilter);
        crackFilter.connect(crackGain);
        crackGain.connect(masterGain);
        session.registerSource(crackSrc, [crackFilter, crackGain]);
      }

      session.armFallback(Math.max(subStop, noiseStop, crackStop) - now);
      sub.start(now);
      sub.stop(subStop);
      noiseSrc.start(now, offset);
      noiseSrc.stop(noiseStop);
      if (crackSrc) {
        crackSrc.start(now, crackOffset);
        crackSrc.stop(crackStop);
      }
    } catch (_) {
      if (session) session.abort();
    }
  }

  function playPickup(rarity = 'common') {
    if (!isReady()) return;

    let session = null;
    try {
      const now = ctx.currentTime;
      const gainScale = acquireVoiceBudget('pickup', now, 2);
      if (gainScale <= 0) return;

      const key = String(rarity || 'common').toLowerCase();
      const spec = RARITY_CHIMES[key] || RARITY_CHIMES.common;
      const underPressure = activeVoices >= SOFT_VOICE_CAP;

      session = createVoiceSession();
      const scheduledVoices = [];
      let maxStop = now;

      for (let i = 0; i < spec.notes.length; i++) {
        const start = now + i * spec.step;
        const noteDur = spec.decay + (i === spec.notes.length - 1 ? 0.06 : 0);
        const end = start + noteDur;

        const osc = ctx.createOscillator();
        osc.type = spec.type;
        osc.frequency.setValueAtTime(safeFreq(spec.notes[i]), start);

        const gain = ctx.createGain();
        const noteGain =
          spec.gain *
          (0.85 + 0.15 * (i / Math.max(1, spec.notes.length - 1))) *
          gainScale;
        const stopAt = applyOneShotEnvelope(gain.gain, start, 0.008, noteGain, end);
        if (stopAt > maxStop) maxStop = stopAt;

        osc.connect(gain);
        gain.connect(masterGain);
        session.registerSource(osc, [gain]);
        scheduledVoices.push({ osc, start, stopAt });

        // Add subtle octave bell shimmer on rare+ pickups (skip under heavy voice load).
        if (!underPressure && spec.shimmer && i === spec.notes.length - 1) {
          const overtone = ctx.createOscillator();
          overtone.type = 'sine';
          overtone.frequency.setValueAtTime(safeFreq(spec.notes[i] * 2), start);

          const overtoneGain = ctx.createGain();
          const overtoneStop = applyOneShotEnvelope(
            overtoneGain.gain,
            start,
            0.012,
            noteGain * 0.28,
            end + 0.08
          );
          if (overtoneStop > maxStop) maxStop = overtoneStop;

          overtone.connect(overtoneGain);
          overtoneGain.connect(masterGain);
          session.registerSource(overtone, [overtoneGain]);
          scheduledVoices.push({ osc: overtone, start, stopAt: overtoneStop });
        }
      }

      session.armFallback(maxStop - now);
      for (let i = 0; i < scheduledVoices.length; i++) {
        const v = scheduledVoices[i];
        v.osc.start(v.start);
        v.osc.stop(v.stopAt);
      }
    } catch (_) {
      if (session) session.abort();
    }
  }

  function playHit(intensity = 1) {
    if (!isReady()) return;

    let session = null;
    try {
      const now = ctx.currentTime;
      const gainScale = acquireVoiceBudget('hit', now, 1);
      if (gainScale <= 0) return;

      const scale =
        gainScale *
        (typeof intensity === 'number' && Number.isFinite(intensity)
          ? clamp(intensity, 0.35, 1.35)
          : 1);

      const pitch = randRange(0.92, 1.08);
      session = createVoiceSession();

      // Layer 1: Tight low-mid impact thud.
      const thudDur = 0.088;
      const osc = ctx.createOscillator();
      osc.type = 'sine';
      osc.frequency.setValueAtTime(safeFreq(175 * pitch), now);
      osc.frequency.exponentialRampToValueAtTime(safeFreq(50), now + thudDur);

      const oscGain = ctx.createGain();
      const oscStop = applyOneShotEnvelope(oscGain.gain, now, 0.004, 0.16 * scale, now + thudDur);

      osc.connect(oscGain);
      oscGain.connect(masterGain);
      session.registerSource(osc, [oscGain]);

      // Layer 2: Crisp contact slap burst.
      const slapDur = 0.048;
      const { src: noiseSrc, offset } = createNoiseSource(false);
      const bp = ctx.createBiquadFilter();
      bp.type = 'bandpass';
      bp.Q.setValueAtTime(1.4, now);
      bp.frequency.setValueAtTime(safeFreq(1650 * pitch), now);

      const noiseGain = ctx.createGain();
      const noiseStop = applyOneShotEnvelope(
        noiseGain.gain,
        now,
        0.003,
        0.1 * scale,
        now + slapDur
      );

      noiseSrc.connect(bp);
      bp.connect(noiseGain);
      noiseGain.connect(masterGain);
      session.registerSource(noiseSrc, [bp, noiseGain]);

      session.armFallback(Math.max(oscStop, noiseStop) - now);
      noiseSrc.start(now, offset);
      noiseSrc.stop(noiseStop);
      osc.start(now);
      osc.stop(oscStop);
    } catch (_) {
      if (session) session.abort();
    }
  }

  return {
    unlock,
    setMuted,
    isMuted,
    playFootstep,
    playDash,
    playThrow,
    playExplosion,
    playPickup,
    playHit,
    getActiveVoiceCount,
  };
}
