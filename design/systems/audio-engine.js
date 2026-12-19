// Procedural WebAudio sound engine for Survival of the Damned.
// Zero external dependencies; lazy-initialized on first user gesture via unlock().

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

  function ensureContext() {
    if (ctx) return ctx;
    if (typeof window === 'undefined') return null;

    const AudioCtx = window.AudioContext || window.webkitAudioContext;
    if (!AudioCtx) return null;

    try {
      ctx = new AudioCtx();
      masterGain = ctx.createGain();
      masterGain.gain.value = muted ? 0 : 1;

      if (typeof ctx.createDynamicsCompressor === 'function') {
        limiter = ctx.createDynamicsCompressor();
        limiter.threshold.value = -8;
        limiter.knee.value = 12;
        limiter.ratio.value = 6;
        limiter.attack.value = 0.003;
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

  function scheduleCleanup(nodes, primarySource, durationSeconds) {
    let cleaned = false;
    let fallbackTimer = null;

    const cleanup = () => {
      if (cleaned) return;
      cleaned = true;
      if (fallbackTimer !== null) {
        clearTimeout(fallbackTimer);
        fallbackTimer = null;
      }
      if (primarySource) {
        try {
          primarySource.onended = null;
        } catch (_) {
          // Ignore cleanup errors on stopped nodes.
        }
      }
      for (let i = 0; i < nodes.length; i++) {
        const node = nodes[i];
        if (!node) continue;
        try {
          node.disconnect();
        } catch (_) {
          // Already disconnected or unsupported.
        }
      }
      nodes.length = 0;
    };

    if (primarySource) {
      primarySource.onended = cleanup;
    }

    const timeoutMs = Math.ceil((durationSeconds + 0.15) * 1000);
    fallbackTimer = setTimeout(cleanup, timeoutMs);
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
        masterGain.gain.cancelScheduledValues(now);
        masterGain.gain.setTargetAtTime(muted ? 0 : 1, now, 0.015);
      } catch (_) {
        masterGain.gain.value = muted ? 0 : 1;
      }
    }
  }

  function isMuted() {
    return muted;
  }

  function playFootstep(biome = 'loop', isSprinting = false) {
    if (!isReady()) return;

    try {
      const now = ctx.currentTime;
      const key = String(biome || 'loop').toLowerCase();
      const profile = BIOME_FOOTSTEP_PROFILES[key] || BIOME_FOOTSTEP_PROFILES.loop;
      const sprinting = Boolean(isSprinting);

      // Subtle left/right alternating inflection so consecutive steps glide naturally.
      stepParity = 1 - stepParity;
      const parityFactor = stepParity === 0 ? 0.97 : 1.03;

      // Sprinting: shorter, tighter burst (35-43ms), higher bandpass cutoff, lighter gain.
      // Walking: soft crisp burst (40-54ms), subtle low thump, gain strictly <= 0.06.
      const baseDur = sprinting ? profile.duration * 0.8 : profile.duration;
      const duration = clamp(baseDur * randRange(0.94, 1.06), 0.035, sprinting ? 0.044 : 0.055);

      const peakGain = sprinting
        ? randRange(0.032, 0.042) // Strictly <= 0.045
        : randRange(0.042, 0.055); // Strictly <= 0.060

      const pitchJitter = sprinting
        ? randRange(0.92, 1.1) * parityFactor
        : randRange(0.95, 1.05) * parityFactor;

      const cutoffMultiplier = sprinting ? 1.22 : 1.0;
      const filterFreq = clamp(profile.filterFreq * cutoffMultiplier * pitchJitter, 420, 6800);

      // Reduce low-end thump further when sprinting so rapid steps never thud.
      const thumpWeight = sprinting ? profile.thumpWeight * 0.52 : profile.thumpWeight;
      const noiseWeight = clamp(1 - thumpWeight, 0.65, 0.94);

      const nodes = [];

      // Dedicated step bus guarantees combined output never exceeds the target peak gain.
      const stepBus = ctx.createGain();
      stepBus.gain.setValueAtTime(peakGain, now);
      stepBus.connect(masterGain);
      nodes.push(stepBus);

      // Layer 1: Gentle bandpass-filtered short noise burst (35-55ms).
      const { src: noiseSrc, offset } = createNoiseSource(profile.usePink);
      const bandpass = ctx.createBiquadFilter();
      bandpass.type = 'bandpass';
      bandpass.frequency.setValueAtTime(filterFreq, now);
      bandpass.Q.setValueAtTime(sprinting ? profile.filterQ * 1.08 : profile.filterQ, now);

      const noiseGain = ctx.createGain();
      const attack = sprinting ? 0.0035 : 0.005;
      noiseGain.gain.setValueAtTime(0.0001, now);
      noiseGain.gain.linearRampToValueAtTime(noiseWeight, now + attack);
      noiseGain.gain.exponentialRampToValueAtTime(0.0001, now + duration);

      noiseSrc.connect(bandpass);
      bandpass.connect(noiseGain);
      noiseGain.connect(stepBus);
      nodes.push(noiseSrc, bandpass, noiseGain);

      // Layer 2: Very soft low-end thump.
      const thumpOsc = ctx.createOscillator();
      thumpOsc.type = 'sine';
      const thumpDur = Math.min(duration * 0.85, sprinting ? 0.032 : 0.044);
      const thumpStart = profile.thumpStart * (sprinting ? 1.12 : 1.0) * pitchJitter;
      const thumpEnd = profile.thumpEnd * (sprinting ? 1.08 : 1.0);
      thumpOsc.frequency.setValueAtTime(thumpStart, now);
      thumpOsc.frequency.exponentialRampToValueAtTime(Math.max(35, thumpEnd), now + thumpDur);

      const thumpGain = ctx.createGain();
      thumpGain.gain.setValueAtTime(0.0001, now);
      thumpGain.gain.linearRampToValueAtTime(thumpWeight, now + 0.004);
      thumpGain.gain.exponentialRampToValueAtTime(0.0001, now + thumpDur);

      thumpOsc.connect(thumpGain);
      thumpGain.connect(stepBus);
      nodes.push(thumpOsc, thumpGain);

      const endTime = now + duration + 0.01;
      scheduleCleanup(nodes, noiseSrc, duration + 0.02);
      noiseSrc.start(now, offset);
      noiseSrc.stop(endTime);
      thumpOsc.start(now);
      thumpOsc.stop(now + thumpDur + 0.008);
    } catch (_) {
      // Never throw from audio playback.
    }
  }

  function playDash() {
    if (!isReady()) return;

    try {
      const now = ctx.currentTime;
      const duration = 0.21;
      const nodes = [];

      // Layer 1: Aerodynamic swept bandpass noise whoosh.
      const { src: noiseSrc, offset } = createNoiseSource(true);
      const filter = ctx.createBiquadFilter();
      filter.type = 'bandpass';
      filter.Q.setValueAtTime(1.55, now);
      filter.frequency.setValueAtTime(380, now);
      filter.frequency.exponentialRampToValueAtTime(1750, now + 0.055);
      filter.frequency.exponentialRampToValueAtTime(620, now + duration);

      const noiseGain = ctx.createGain();
      noiseGain.gain.setValueAtTime(0.0001, now);
      noiseGain.gain.linearRampToValueAtTime(0.15, now + 0.024);
      noiseGain.gain.exponentialRampToValueAtTime(0.0001, now + duration);

      noiseSrc.connect(filter);
      filter.connect(noiseGain);
      noiseGain.connect(masterGain);
      nodes.push(noiseSrc, filter, noiseGain);

      // Layer 2: Subtle kinetic pitch glide.
      const osc = ctx.createOscillator();
      osc.type = 'triangle';
      const oscDur = 0.13;
      osc.frequency.setValueAtTime(240, now);
      osc.frequency.exponentialRampToValueAtTime(520, now + 0.045);
      osc.frequency.exponentialRampToValueAtTime(170, now + oscDur);

      const oscGain = ctx.createGain();
      oscGain.gain.setValueAtTime(0.0001, now);
      oscGain.gain.linearRampToValueAtTime(0.05, now + 0.015);
      oscGain.gain.exponentialRampToValueAtTime(0.0001, now + oscDur);

      osc.connect(oscGain);
      oscGain.connect(masterGain);
      nodes.push(osc, oscGain);

      const endTime = now + duration + 0.015;
      scheduleCleanup(nodes, noiseSrc, duration + 0.02);
      noiseSrc.start(now, offset);
      noiseSrc.stop(endTime);
      osc.start(now);
      osc.stop(now + oscDur + 0.01);
    } catch (_) {
      // Safe no-op on audio error.
    }
  }

  function playThrow() {
    if (!isReady()) return;

    try {
      const now = ctx.currentTime;
      const duration = 0.115;
      const nodes = [];

      // Layer 1: Crisp whip-air release burst.
      const { src: noiseSrc, offset } = createNoiseSource(false);
      const filter = ctx.createBiquadFilter();
      filter.type = 'bandpass';
      filter.Q.setValueAtTime(2.1, now);
      filter.frequency.setValueAtTime(880 * randRange(0.94, 1.06), now);
      filter.frequency.exponentialRampToValueAtTime(2650, now + duration * 0.85);

      const noiseGain = ctx.createGain();
      noiseGain.gain.setValueAtTime(0.0001, now);
      noiseGain.gain.linearRampToValueAtTime(0.11, now + 0.014);
      noiseGain.gain.exponentialRampToValueAtTime(0.0001, now + duration);

      noiseSrc.connect(filter);
      filter.connect(noiseGain);
      noiseGain.connect(masterGain);
      nodes.push(noiseSrc, filter, noiseGain);

      // Layer 2: Short tactile flick transient.
      const osc = ctx.createOscillator();
      osc.type = 'triangle';
      const oscDur = 0.075;
      osc.frequency.setValueAtTime(410 * randRange(0.95, 1.05), now);
      osc.frequency.exponentialRampToValueAtTime(165, now + oscDur);

      const oscGain = ctx.createGain();
      oscGain.gain.setValueAtTime(0.0001, now);
      oscGain.gain.linearRampToValueAtTime(0.06, now + 0.008);
      oscGain.gain.exponentialRampToValueAtTime(0.0001, now + oscDur);

      osc.connect(oscGain);
      oscGain.connect(masterGain);
      nodes.push(osc, oscGain);

      const endTime = now + duration + 0.01;
      scheduleCleanup(nodes, noiseSrc, duration + 0.02);
      noiseSrc.start(now, offset);
      noiseSrc.stop(endTime);
      osc.start(now);
      osc.stop(now + oscDur + 0.01);
    } catch (_) {
      // Safe no-op on audio error.
    }
  }

  function playExplosion(type = 'frag') {
    if (!isReady()) return;

    try {
      const now = ctx.currentTime;
      const kind = String(type || 'frag').toLowerCase();
      const nodes = [];

      if (kind === 'emp' || kind === 'electric' || kind === 'shock') {
        const duration = 0.36;

        // Resonant electric zap sweep.
        const osc = ctx.createOscillator();
        osc.type = 'sawtooth';
        osc.frequency.setValueAtTime(860, now);
        osc.frequency.exponentialRampToValueAtTime(58, now + duration * 0.9);

        const oscFilter = ctx.createBiquadFilter();
        oscFilter.type = 'lowpass';
        oscFilter.Q.setValueAtTime(4.5, now);
        oscFilter.frequency.setValueAtTime(2800, now);
        oscFilter.frequency.exponentialRampToValueAtTime(220, now + duration);

        const oscGain = ctx.createGain();
        oscGain.gain.setValueAtTime(0.0001, now);
        oscGain.gain.linearRampToValueAtTime(0.16, now + 0.008);
        oscGain.gain.exponentialRampToValueAtTime(0.0001, now + duration);

        osc.connect(oscFilter);
        oscFilter.connect(oscGain);
        oscGain.connect(masterGain);
        nodes.push(osc, oscFilter, oscGain);

        // High-frequency crackle burst.
        const { src: noiseSrc, offset } = createNoiseSource(false);
        const bp = ctx.createBiquadFilter();
        bp.type = 'bandpass';
        bp.Q.setValueAtTime(3.2, now);
        bp.frequency.setValueAtTime(3400, now);
        bp.frequency.exponentialRampToValueAtTime(520, now + duration);

        const noiseGain = ctx.createGain();
        noiseGain.gain.setValueAtTime(0.0001, now);
        noiseGain.gain.linearRampToValueAtTime(0.14, now + 0.01);
        noiseGain.gain.exponentialRampToValueAtTime(0.0001, now + duration);

        noiseSrc.connect(bp);
        bp.connect(noiseGain);
        noiseGain.connect(masterGain);
        nodes.push(noiseSrc, bp, noiseGain);

        scheduleCleanup(nodes, noiseSrc, duration + 0.03);
        osc.start(now);
        osc.stop(now + duration + 0.01);
        noiseSrc.start(now, offset);
        noiseSrc.stop(now + duration + 0.015);
        return;
      }

      if (kind === 'frost' || kind === 'cryo' || kind === 'ice') {
        const duration = 0.34;

        // Crystalline highpass burst.
        const { src: noiseSrc, offset } = createNoiseSource(false);
        const hp = ctx.createBiquadFilter();
        hp.type = 'bandpass';
        hp.Q.setValueAtTime(1.4, now);
        hp.frequency.setValueAtTime(3600, now);
        hp.frequency.exponentialRampToValueAtTime(1150, now + duration);

        const noiseGain = ctx.createGain();
        noiseGain.gain.setValueAtTime(0.0001, now);
        noiseGain.gain.linearRampToValueAtTime(0.16, now + 0.006);
        noiseGain.gain.exponentialRampToValueAtTime(0.0001, now + duration);

        noiseSrc.connect(hp);
        hp.connect(noiseGain);
        noiseGain.connect(masterGain);
        nodes.push(noiseSrc, hp, noiseGain);

        // Shimmering ice-shard harmonics.
        const freqs = [1920, 2860, 3980];
        for (let i = 0; i < freqs.length; i++) {
          const chime = ctx.createOscillator();
          chime.type = 'sine';
          chime.frequency.setValueAtTime(freqs[i] * randRange(0.97, 1.03), now);
          const chimeGain = ctx.createGain();
          chimeGain.gain.setValueAtTime(0.0001, now);
          chimeGain.gain.linearRampToValueAtTime(0.045 / (i + 1), now + 0.005);
          chimeGain.gain.exponentialRampToValueAtTime(0.0001, now + 0.18 + i * 0.04);
          chime.connect(chimeGain);
          chimeGain.connect(masterGain);
          chime.start(now);
          chime.stop(now + 0.28 + i * 0.04);
          nodes.push(chime, chimeGain);
        }

        // Tight sub thump.
        const sub = ctx.createOscillator();
        sub.type = 'sine';
        sub.frequency.setValueAtTime(110, now);
        sub.frequency.exponentialRampToValueAtTime(38, now + 0.18);
        const subGain = ctx.createGain();
        subGain.gain.setValueAtTime(0.0001, now);
        subGain.gain.linearRampToValueAtTime(0.16, now + 0.005);
        subGain.gain.exponentialRampToValueAtTime(0.0001, now + 0.18);
        sub.connect(subGain);
        subGain.connect(masterGain);
        sub.start(now);
        sub.stop(now + 0.19);
        nodes.push(sub, subGain);

        scheduleCleanup(nodes, noiseSrc, duration + 0.03);
        noiseSrc.start(now, offset);
        noiseSrc.stop(now + duration + 0.015);
        return;
      }

      if (kind === 'fire' || kind === 'incendiary' || kind === 'molotov' || kind === 'plasma') {
        const duration = 0.52;

        // Blooming thermal roar.
        const { src: noiseSrc, offset } = createNoiseSource(true);
        const filter = ctx.createBiquadFilter();
        filter.type = 'bandpass';
        filter.Q.setValueAtTime(0.9, now);
        filter.frequency.setValueAtTime(920, now);
        filter.frequency.exponentialRampToValueAtTime(240, now + duration);

        const noiseGain = ctx.createGain();
        noiseGain.gain.setValueAtTime(0.0001, now);
        noiseGain.gain.linearRampToValueAtTime(0.22, now + 0.035);
        noiseGain.gain.exponentialRampToValueAtTime(0.0001, now + duration);

        noiseSrc.connect(filter);
        filter.connect(noiseGain);
        noiseGain.connect(masterGain);
        nodes.push(noiseSrc, filter, noiseGain);

        // Warm sub bloom.
        const sub = ctx.createOscillator();
        sub.type = 'sine';
        sub.frequency.setValueAtTime(95, now);
        sub.frequency.exponentialRampToValueAtTime(34, now + 0.3);
        const subGain = ctx.createGain();
        subGain.gain.setValueAtTime(0.0001, now);
        subGain.gain.linearRampToValueAtTime(0.18, now + 0.015);
        subGain.gain.exponentialRampToValueAtTime(0.0001, now + 0.3);
        sub.connect(subGain);
        subGain.connect(masterGain);
        sub.start(now);
        sub.stop(now + 0.32);
        nodes.push(sub, subGain);

        scheduleCleanup(nodes, noiseSrc, duration + 0.03);
        noiseSrc.start(now, offset);
        noiseSrc.stop(now + duration + 0.015);
        return;
      }

      if (kind === 'gas' || kind === 'smoke' || kind === 'toxic' || kind === 'acid') {
        const duration = 0.48;

        // Pressurized hiss release.
        const { src: noiseSrc, offset } = createNoiseSource(false);
        const bp = ctx.createBiquadFilter();
        bp.type = 'bandpass';
        bp.Q.setValueAtTime(1.2, now);
        bp.frequency.setValueAtTime(1850, now);
        bp.frequency.exponentialRampToValueAtTime(640, now + duration);

        const noiseGain = ctx.createGain();
        noiseGain.gain.setValueAtTime(0.0001, now);
        noiseGain.gain.linearRampToValueAtTime(0.15, now + 0.02);
        noiseGain.gain.exponentialRampToValueAtTime(0.0001, now + duration);

        noiseSrc.connect(bp);
        bp.connect(noiseGain);
        noiseGain.connect(masterGain);
        nodes.push(noiseSrc, bp, noiseGain);

        // Canister pop.
        const pop = ctx.createOscillator();
        pop.type = 'triangle';
        pop.frequency.setValueAtTime(190, now);
        pop.frequency.exponentialRampToValueAtTime(55, now + 0.09);
        const popGain = ctx.createGain();
        popGain.gain.setValueAtTime(0.0001, now);
        popGain.gain.linearRampToValueAtTime(0.13, now + 0.004);
        popGain.gain.exponentialRampToValueAtTime(0.0001, now + 0.09);
        pop.connect(popGain);
        popGain.connect(masterGain);
        pop.start(now);
        pop.stop(now + 0.1);
        nodes.push(pop, popGain);

        scheduleCleanup(nodes, noiseSrc, duration + 0.03);
        noiseSrc.start(now, offset);
        noiseSrc.stop(now + duration + 0.015);
        return;
      }

      // Default / 'frag' / 'grenade' / 'small'
      const isSmall = kind === 'small' || kind === 'mini';
      const duration = isSmall ? 0.28 : 0.44;
      const bodyGainLevel = isSmall ? 0.17 : 0.24;
      const subGainLevel = isSmall ? 0.18 : 0.26;

      // Sub-bass punch drop.
      const sub = ctx.createOscillator();
      sub.type = 'sine';
      const subDur = isSmall ? 0.2 : 0.34;
      sub.frequency.setValueAtTime(isSmall ? 130 : 115, now);
      sub.frequency.exponentialRampToValueAtTime(28, now + subDur);

      const subGain = ctx.createGain();
      subGain.gain.setValueAtTime(0.0001, now);
      subGain.gain.linearRampToValueAtTime(subGainLevel, now + 0.006);
      subGain.gain.exponentialRampToValueAtTime(0.0001, now + subDur);

      sub.connect(subGain);
      subGain.connect(masterGain);
      nodes.push(sub, subGain);

      // Swept lowpass noise roar.
      const { src: noiseSrc, offset } = createNoiseSource(true);
      const lowpass = ctx.createBiquadFilter();
      lowpass.type = 'lowpass';
      lowpass.Q.setValueAtTime(0.85, now);
      lowpass.frequency.setValueAtTime(isSmall ? 1600 : 1350, now);
      lowpass.frequency.exponentialRampToValueAtTime(160, now + duration);

      const noiseGain = ctx.createGain();
      noiseGain.gain.setValueAtTime(0.0001, now);
      noiseGain.gain.linearRampToValueAtTime(bodyGainLevel, now + 0.008);
      noiseGain.gain.exponentialRampToValueAtTime(0.0001, now + duration);

      noiseSrc.connect(lowpass);
      lowpass.connect(noiseGain);
      noiseGain.connect(masterGain);
      nodes.push(noiseSrc, lowpass, noiseGain);

      // Brief crisp crack transient.
      const { src: crackSrc, offset: crackOffset } = createNoiseSource(false);
      const crackFilter = ctx.createBiquadFilter();
      crackFilter.type = 'bandpass';
      crackFilter.Q.setValueAtTime(1.5, now);
      crackFilter.frequency.setValueAtTime(2400, now);

      const crackGain = ctx.createGain();
      crackGain.gain.setValueAtTime(0.0001, now);
      crackGain.gain.linearRampToValueAtTime(isSmall ? 0.1 : 0.14, now + 0.003);
      crackGain.gain.exponentialRampToValueAtTime(0.0001, now + 0.048);

      crackSrc.connect(crackFilter);
      crackFilter.connect(crackGain);
      crackGain.connect(masterGain);
      nodes.push(crackSrc, crackFilter, crackGain);

      scheduleCleanup(nodes, noiseSrc, duration + 0.03);
      sub.start(now);
      sub.stop(now + subDur + 0.015);
      crackSrc.start(now, crackOffset);
      crackSrc.stop(now + 0.055);
      noiseSrc.start(now, offset);
      noiseSrc.stop(now + duration + 0.015);
    } catch (_) {
      // Safe no-op on audio error.
    }
  }

  function playPickup(rarity = 'common') {
    if (!isReady()) return;

    try {
      const now = ctx.currentTime;
      const key = String(rarity || 'common').toLowerCase();
      const spec = RARITY_CHIMES[key] || RARITY_CHIMES.common;
      const nodes = [];

      const scheduledVoices = [];
      let lastOsc = null;
      let totalDuration = 0;

      for (let i = 0; i < spec.notes.length; i++) {
        const start = now + i * spec.step;
        const noteDur = spec.decay + (i === spec.notes.length - 1 ? 0.06 : 0);
        const end = start + noteDur;
        if (end - now > totalDuration) {
          totalDuration = end - now;
        }

        const osc = ctx.createOscillator();
        osc.type = spec.type;
        osc.frequency.setValueAtTime(spec.notes[i], start);

        const gain = ctx.createGain();
        const noteGain = spec.gain * (0.85 + 0.15 * (i / Math.max(1, spec.notes.length - 1)));
        gain.gain.setValueAtTime(0.0001, start);
        gain.gain.linearRampToValueAtTime(noteGain, start + 0.008);
        gain.gain.exponentialRampToValueAtTime(0.0001, end);

        osc.connect(gain);
        gain.connect(masterGain);

        nodes.push(osc, gain);
        scheduledVoices.push({ osc, start, stopAt: end + 0.01 });
        lastOsc = osc;

        // Add subtle octave bell shimmer on rare+ pickups.
        if (spec.shimmer && i === spec.notes.length - 1) {
          const overtone = ctx.createOscillator();
          overtone.type = 'sine';
          overtone.frequency.setValueAtTime(spec.notes[i] * 2, start);

          const overtoneGain = ctx.createGain();
          const overtoneEnd = end + 0.08;
          if (overtoneEnd - now > totalDuration) {
            totalDuration = overtoneEnd - now;
          }
          overtoneGain.gain.setValueAtTime(0.0001, start);
          overtoneGain.gain.linearRampToValueAtTime(noteGain * 0.28, start + 0.012);
          overtoneGain.gain.exponentialRampToValueAtTime(0.0001, overtoneEnd);

          overtone.connect(overtoneGain);
          overtoneGain.connect(masterGain);

          nodes.push(overtone, overtoneGain);
          scheduledVoices.push({ osc: overtone, start, stopAt: overtoneEnd + 0.01 });
          lastOsc = overtone;
        }
      }

      scheduleCleanup(nodes, lastOsc, totalDuration + 0.03);
      for (let i = 0; i < scheduledVoices.length; i++) {
        const v = scheduledVoices[i];
        v.osc.start(v.start);
        v.osc.stop(v.stopAt);
      }
    } catch (_) {
      // Safe no-op on audio error.
    }
  }

  function playHit() {
    if (!isReady()) return;

    try {
      const now = ctx.currentTime;
      const nodes = [];
      const pitch = randRange(0.92, 1.08);

      // Layer 1: Tight low-mid impact thud.
      const thudDur = 0.088;
      const osc = ctx.createOscillator();
      osc.type = 'sine';
      osc.frequency.setValueAtTime(175 * pitch, now);
      osc.frequency.exponentialRampToValueAtTime(50, now + thudDur);

      const oscGain = ctx.createGain();
      oscGain.gain.setValueAtTime(0.0001, now);
      oscGain.gain.linearRampToValueAtTime(0.16, now + 0.004);
      oscGain.gain.exponentialRampToValueAtTime(0.0001, now + thudDur);

      osc.connect(oscGain);
      oscGain.connect(masterGain);
      nodes.push(osc, oscGain);

      // Layer 2: Crisp contact slap burst.
      const slapDur = 0.048;
      const { src: noiseSrc, offset } = createNoiseSource(false);
      const bp = ctx.createBiquadFilter();
      bp.type = 'bandpass';
      bp.Q.setValueAtTime(1.4, now);
      bp.frequency.setValueAtTime(1650 * pitch, now);

      const noiseGain = ctx.createGain();
      noiseGain.gain.setValueAtTime(0.0001, now);
      noiseGain.gain.linearRampToValueAtTime(0.1, now + 0.003);
      noiseGain.gain.exponentialRampToValueAtTime(0.0001, now + slapDur);

      noiseSrc.connect(bp);
      bp.connect(noiseGain);
      noiseGain.connect(masterGain);
      nodes.push(noiseSrc, bp, noiseGain);

      scheduleCleanup(nodes, osc, thudDur + 0.02);
      noiseSrc.start(now, offset);
      noiseSrc.stop(now + slapDur + 0.01);
      osc.start(now);
      osc.stop(now + thudDur + 0.01);
    } catch (_) {
      // Safe no-op on audio error.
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
  };
}
