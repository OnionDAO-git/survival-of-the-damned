// Survival of the Damned — Procedural Adaptive Music Engine ("Night Circuit")
// 100% original copyright-free WebAudio synthesis; zero external imports or samples.
// Features:
// - Seamless, click-free equal-power calm <-> battle dual-bus crossfade (all ramps clamped >= 0.0001)
// - Guaranteed .disconnect() on onended (+ fallback timer) for every Oscillator, BufferSource, Filter, & Gain node
// - Soft active-voice cap, lookahead audio-clock scheduler, and anti-burst catch-up guards
// - Harmonically locked F# minor atmospheric exploration pads, Rhodes comping, biome chimes, and driving battle groove

const MIN_RAMP = 0.0001;
const MASTER_LEVEL = 0.21;
const SOFT_VOICE_CAP = 20;
const HARD_VOICE_CAP = 30;
const LOOKAHEAD_SEC = 0.14;
const MAX_STEPS_PER_UPDATE = 4;

// 96 BPM 16th-note step duration (~0.15625s) with subtle 56:44 swing
const STEP_SEC = 60 / 96 / 4;
const PAD_INTERVAL_SEC = 4.6;
const PAD_DURATION_SEC = 5.6;

const midiToHz = (note) => 440 * Math.pow(2, (note - 69) / 12);

// 4-bar F# minor harmonic progression: F#m9 -> Dmaj9 -> Amaj7 -> E6/9
// Shared across BOTH calm and battle buses so crossfades are always 100% consonant.
const CHORDS = [
  { root: 30, pad: [42, 49, 52, 57, 61], comp: [52, 57, 61, 68] }, // F#m9
  { root: 38, pad: [38, 45, 50, 54, 61], comp: [54, 57, 61, 64] }, // Dmaj9
  { root: 33, pad: [45, 52, 56, 61, 64], comp: [52, 56, 61, 64] }, // Amaj7
  { root: 28, pad: [40, 47, 52, 56, 61], comp: [52, 56, 59, 66] }, // E6/9
];

// Biome atmospheric palettes (calm lowpass ceiling, Rhodes tine level, shimmer notes, lead cutoff)
const BIOME_PALETTES = {
  loop: {
    calmCutoff: 1450,
    tineLevel: 0.22,
    pulseCutoff: 1350,
    shimmer: [66, 69, 73, 76], // F#4, A4, C#5, E5
  },
  forest: {
    calmCutoff: 1100,
    tineLevel: 0.16,
    pulseCutoff: 980,
    shimmer: [64, 66, 69, 73], // Warm natural minor woodwind tint
  },
  snow: {
    calmCutoff: 1750,
    tineLevel: 0.30,
    pulseCutoff: 1620,
    shimmer: [73, 76, 78, 81], // Crystalline high arctic bells
  },
  desert: {
    calmCutoff: 1300,
    tineLevel: 0.25,
    pulseCutoff: 1180,
    shimmer: [66, 67, 73, 74], // Sunscorch modal inflection
  },
  wasteland: {
    calmCutoff: 880,
    tineLevel: 0.12,
    pulseCutoff: 820,
    shimmer: [54, 57, 61, 64], // Deep brooding fallout overtones
  },
};

// Gentle Rhodes comping rhythms per 4-bar phrase: [step, lengthInSteps, accent]
const COMP_PATTERNS = [
  [[0, 4.5, 0.95], [7, 1.8, 0.70], [10, 3.2, 0.82]],
  [[0, 3.5, 0.86], [6, 4.0, 0.96], [14, 1.4, 0.60]],
  [[0, 6.0, 0.95], [11, 2.8, 0.78]],
  [[2, 3.2, 0.90], [7, 1.4, 0.65], [10, 3.8, 0.86]],
];

// Battle drum & synth bass patterns (only scheduled onto battleBus when battleIntensity >= 0.025)
const BATTLE_KICKS = [
  [0, 3, 7, 10],
  [0, 6, 8, 11],
  [0, 7, 9, 14],
  [0, 3, 6, 10, 14],
];

// [step, semitoneOffsetFromRoot, lengthInSteps, optionalGlideFromOffset]
const BATTLE_BASS = [
  [[0, 0, 3.6], [4, 0, 1.8], [7, 7, 1.6], [10, 0, 2.8], [14, 12, 1.4, 7]],
  [[0, 0, 3.2], [6, -5, 1.6], [8, 0, 3.6], [13, 7, 1.8]],
  [[0, 0, 4.0], [7, 12, 1.5], [9, 7, 3.0], [14, 0, 1.5]],
  [[0, 0, 3.5], [6, 7, 1.8], [10, 12, 2.6, 7], [14, 1, 1.2]],
];

// Tension arpeggio lead phrases in F# minor: [step, midiNote, lengthInSteps, optionalGlideFrom]
const BATTLE_LEAD = {
  0: [[3, 66, 1.1], [5, 69, 0.8], [6, 73, 1.6], [10, 71, 0.9], [11, 69, 1.9]],
  1: [[2, 73, 1.4, 69], [6, 69, 1.2], [10, 66, 2.0, 69]],
  2: [[4, 64, 1.0], [7, 68, 1.1], [10, 69, 1.8], [14, 73, 1.2]],
  3: [[2, 71, 1.6, 68], [6, 68, 1.2], [10, 66, 1.6], [13, 64, 1.8]],
};

// Lyrical calm whistle / atmospheric motif (plays softly on calmBus every few bars)
const CALM_WHISTLE = {
  1: [[2, 69, 3.6, 66], [8, 66, 2.6, 69]],
  3: [[4, 68, 3.4, 64], [10, 66, 2.8, 68]],
  5: [[2, 73, 3.0, 69], [9, 66, 3.6, 69]],
  7: [[0, 71, 3.6, 68], [7, 68, 2.8, 71]],
  10: [[3, 64, 4.2, 61], [10, 61, 2.8]],
  13: [[2, 69, 3.6, 66], [8, 66, 2.6, 69]],
  15: [[2, 68, 3.4, 71], [8, 66, 2.8]],
};

function clamp(value, min, max) {
  return value < min ? min : value > max ? max : value;
}

function safeExp(value) {
  return Number.isFinite(value) && value > MIN_RAMP ? value : MIN_RAMP;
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

export function createMusicEngine() {
  let ctx = null;
  let masterGain = null;
  let limiter = null;
  let calmBus = null;
  let calmFilter = null;
  let battleBus = null;
  let battleFilter = null;
  let noiseBuffer = null;

  let muted = false;
  let started = false;
  let currentBiome = 'loop';
  let palette = BIOME_PALETTES.loop;

  let battleIntensity = 0;
  let combatHoldTimer = 0;

  let epoch = 0;
  let nextStep = 0;
  let nextPadTime = 0;
  let padChordIndex = 0;

  let activeVoices = 0;
  let maxFreq = 18000;

  // Track last applied bus targets to avoid redundant automation events every frame.
  let lastCalmGain = -1;
  let lastBattleGain = -1;
  let lastCalmCutoff = -1;
  let lastBattleCutoff = -1;
  let lastMixUpdateTime = -1;

  function safeFreq(freq) {
    const val = Number.isFinite(freq) ? freq : 440;
    return clamp(val, 24, maxFreq);
  }

  function ensureContext() {
    if (ctx) return true;

    const AudioCtx =
      (typeof globalThis !== 'undefined' && (globalThis.AudioContext || globalThis.webkitAudioContext)) ||
      (typeof window !== 'undefined' && (window.AudioContext || window.webkitAudioContext));
    if (!AudioCtx) return false;

    try {
      ctx = new AudioCtx();
      maxFreq = Math.min(18000, Math.max(4000, (ctx.sampleRate || 44100) * 0.45));

      masterGain = ctx.createGain();
      masterGain.gain.value = muted ? 0 : MASTER_LEVEL;

      if (typeof ctx.createDynamicsCompressor === 'function') {
        limiter = ctx.createDynamicsCompressor();
        limiter.threshold.value = -10;
        limiter.knee.value = 12;
        limiter.ratio.value = 6;
        limiter.attack.value = 0.003;
        limiter.release.value = 0.14;
        masterGain.connect(limiter);
        limiter.connect(ctx.destination);
      } else {
        masterGain.connect(ctx.destination);
      }

      // Dedicated Calm Bus + warm tone-shaping lowpass filter
      calmBus = ctx.createGain();
      calmBus.gain.value = 1.0;
      calmFilter = ctx.createBiquadFilter();
      calmFilter.type = 'lowpass';
      calmFilter.Q.value = 0.7;
      calmFilter.frequency.value = safeFreq(palette.calmCutoff);
      calmBus.connect(calmFilter);
      calmFilter.connect(masterGain);

      // Dedicated Battle Bus + dynamic opening lowpass filter (starts at MIN_RAMP > 0 for click-free ramps)
      battleBus = ctx.createGain();
      battleBus.gain.value = MIN_RAMP;
      battleFilter = ctx.createBiquadFilter();
      battleFilter.type = 'lowpass';
      battleFilter.Q.value = 0.85;
      battleFilter.frequency.value = safeFreq(380);
      battleBus.connect(battleFilter);
      battleFilter.connect(masterGain);

      // Shared 1-second white noise buffer for percussion (never reallocated)
      const sampleRate = ctx.sampleRate || 44100;
      noiseBuffer = ctx.createBuffer(1, sampleRate, sampleRate);
      const data = noiseBuffer.getChannelData(0);
      for (let i = 0; i < data.length; i++) {
        data[i] = Math.random() * 2 - 1;
      }

      const now = ctx.currentTime;
      epoch = now + 0.04;
      nextStep = 0;
      nextPadTime = now + 0.04;
      padChordIndex = 0;
      return true;
    } catch (_) {
      ctx = null;
      masterGain = null;
      limiter = null;
      calmBus = null;
      calmFilter = null;
      battleBus = null;
      battleFilter = null;
      noiseBuffer = null;
      return false;
    }
  }

  // Soft active-voice cap with priority awareness.
  // priority: 0 = ornaments/hats/tines, 1 = comp/lead/snare, 2 = pads/kick/bass
  function acquireVoiceScale(priority = 1) {
    if (priority === 0 && activeVoices >= SOFT_VOICE_CAP) return 0;
    if (priority === 1 && activeVoices >= HARD_VOICE_CAP) return 0;
    if (activeVoices >= HARD_VOICE_CAP + 4) return 0;
    if (activeVoices <= SOFT_VOICE_CAP) return 1;
    const over = activeVoices - SOFT_VOICE_CAP;
    const span = Math.max(1, HARD_VOICE_CAP - SOFT_VOICE_CAP + 4);
    return clamp(1 - (over / span) * 0.52, 0.45, 1);
  }

  // Tracks every transient node for a voice/chord so EVERY OscillatorNode,
  // AudioBufferSourceNode, BiquadFilterNode, and GainNode is guaranteed to
  // disconnect on onended (with an idempotent safety fallback timer).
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
          // Ignore on released nodes.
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

    function registerSource(source, branchNodes = []) {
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

    function armFallback(endTimeSec) {
      if (pendingSources === 0) {
        cleanupShared();
        return;
      }
      const now = ctx ? ctx.currentTime : 0;
      const delaySec = Math.max(0.05, endTimeSec - now + 0.25);
      fallbackTimer = setTimeout(() => {
        fallbackTimer = null;
        for (let i = 0; i < branches.length; i++) {
          finalizeBranch(branches[i]);
        }
        cleanupShared();
      }, Math.ceil(delaySec * 1000));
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

  // Click-free one-shot voice builder routed to either calmBus or battleBus.
  function playVoice({
    bus,
    source,
    startTime,
    duration,
    level,
    attack = 0.008,
    sustain = 0,
    filterType = null,
    filterFreq = 0,
    filterQ = 0.9,
    bufferOffset = 0,
    priority = 1,
  }) {
    if (!ctx || !bus || !source) return;
    const scale = acquireVoiceScale(priority);
    if (scale <= 0) {
      safeDisconnect(source);
      return;
    }

    let session = null;
    try {
      const now = ctx.currentTime;
      const t0 = Math.max(now, startTime);
      const dur = Math.max(0.025, duration);
      const peak = safeExp(level * scale);
      const end = t0 + dur;
      const tAttack = Math.min(t0 + Math.max(0.002, attack), end - 0.012);

      const branchNodes = [];
      let lastNode = source;

      if (filterType && filterFreq > 0) {
        const filt = ctx.createBiquadFilter();
        filt.type = filterType;
        filt.Q.setValueAtTime(clamp(filterQ, 0.2, 12), t0);
        filt.frequency.setValueAtTime(safeFreq(filterFreq), t0);
        lastNode.connect(filt);
        lastNode = filt;
        branchNodes.push(filt);
      }

      const amp = ctx.createGain();
      lastNode.connect(amp);
      amp.connect(bus);
      branchNodes.push(amp);

      // Click-free envelope: all exponential endpoints strictly >= MIN_RAMP (0.0001),
      // followed by a short linear tail to 0 before stop().
      amp.gain.setValueAtTime(MIN_RAMP, t0);
      amp.gain.linearRampToValueAtTime(peak, tAttack);

      const decayEnd = Math.max(tAttack + 0.006, end - 0.006);
      if (sustain > 0) {
        const holdTime = Math.max(tAttack + 0.004, end - Math.min(0.1, dur * 0.35));
        amp.gain.linearRampToValueAtTime(safeExp(peak * clamp(sustain, 0.05, 1)), holdTime);
        amp.gain.exponentialRampToValueAtTime(MIN_RAMP, decayEnd);
      } else {
        amp.gain.exponentialRampToValueAtTime(MIN_RAMP, decayEnd);
      }
      amp.gain.linearRampToValueAtTime(0, end);

      const stopAt = end + 0.008;
      session = createVoiceSession();
      session.registerSource(source, branchNodes);
      session.armFallback(stopAt);

      if (source.buffer) {
        source.start(t0, bufferOffset);
      } else {
        source.start(t0);
      }
      source.stop(stopAt);
    } catch (_) {
      if (session) session.abort();
      else safeDisconnect(source);
    }
  }

  function playTone({
    bus,
    type = 'sine',
    time,
    freq,
    duration,
    level,
    fromFreq = freq,
    attack = 0.009,
    sustain = 0.55,
    cutoff = 0,
    priority = 1,
  }) {
    if (!ctx || !bus) return;
    const osc = ctx.createOscillator();
    osc.type = type;
    const t0 = Math.max(ctx.currentTime, time);
    const startHz = safeFreq(fromFreq);
    const targetHz = safeFreq(freq);
    osc.frequency.setValueAtTime(startHz, t0);
    if (Math.abs(startHz - targetHz) > 0.25) {
      const glideEnd = t0 + Math.min(0.11, Math.max(0.015, duration * 0.33));
      osc.frequency.exponentialRampToValueAtTime(targetHz, glideEnd);
    }
    playVoice({
      bus,
      source: osc,
      startTime: t0,
      duration,
      level,
      attack,
      sustain,
      filterType: cutoff > 0 ? 'lowpass' : null,
      filterFreq: cutoff,
      priority,
    });
  }

  function playNoiseHit({
    bus,
    time,
    duration,
    level,
    cutoff,
    filterType = 'highpass',
    filterQ = 1.0,
    priority = 0,
  }) {
    if (!ctx || !bus || !noiseBuffer) return;
    const src = ctx.createBufferSource();
    src.buffer = noiseBuffer;
    src.loop = true;
    const offset = Math.random() * Math.max(0.01, noiseBuffer.duration - 0.15);
    playVoice({
      bus,
      source: src,
      startTime: time,
      duration,
      level,
      attack: 0.002,
      sustain: 0,
      filterType,
      filterFreq: cutoff,
      filterQ,
      bufferOffset: offset,
      priority,
    });
  }

  // Lush overlapping atmospheric calm pad chord routed into calmBus.
  // Shared chord filter & envelope gain are guaranteed to disconnect when the last
  // chord oscillator fires onended (zero filter/gain node leaks over hours of play).
  function scheduleCalmPad(startTime, chordIdx) {
    if (!ctx || !calmBus) return;
    const scale = acquireVoiceScale(2);
    if (scale <= 0) return;

    let session = null;
    try {
      const now = ctx.currentTime;
      const t0 = Math.max(now, startTime);
      const dur = PAD_DURATION_SEC;
      const chord = CHORDS[chordIdx % CHORDS.length];

      const filter = ctx.createBiquadFilter();
      filter.type = 'lowpass';
      filter.Q.setValueAtTime(0.75, t0);
      const baseCut = safeFreq(Math.min(palette.calmCutoff * 0.62, 620));
      const peakCut = safeFreq(Math.min(palette.calmCutoff * 0.92, 980));
      filter.frequency.setValueAtTime(baseCut, t0);
      filter.frequency.linearRampToValueAtTime(peakCut, t0 + dur * 0.48);
      filter.frequency.linearRampToValueAtTime(baseCut * 0.88, t0 + dur);

      const env = ctx.createGain();
      const padPeak = safeExp(0.115 * scale);
      env.gain.setValueAtTime(MIN_RAMP, t0);
      env.gain.linearRampToValueAtTime(padPeak, t0 + 1.35);
      env.gain.setValueAtTime(padPeak, t0 + dur - 1.65);
      env.gain.exponentialRampToValueAtTime(MIN_RAMP, t0 + dur - 0.015);
      env.gain.linearRampToValueAtTime(0, t0 + dur);

      filter.connect(env);
      env.connect(calmBus);

      // Shared chord nodes disconnect automatically once all oscillators end.
      session = createVoiceSession([filter, env]);

      const padNotes = chord.pad;
      const voiceCount = activeVoices >= SOFT_VOICE_CAP ? 3 : padNotes.length;
      const stopAt = t0 + dur + 0.015;
      const oscs = [];

      for (let i = 0; i < voiceCount; i++) {
        const osc = ctx.createOscillator();
        osc.type = i === 0 ? 'triangle' : 'sine';
        const detuneRatio = 1 + (i - (voiceCount - 1) * 0.5) * 0.0014;
        osc.frequency.setValueAtTime(safeFreq(midiToHz(padNotes[i]) * detuneRatio), t0);
        osc.connect(filter);
        session.registerSource(osc, []);
        oscs.push(osc);
      }

      session.armFallback(stopAt);
      for (let i = 0; i < oscs.length; i++) {
        oscs[i].start(t0);
        oscs[i].stop(stopAt);
      }

      // Delicate biome atmospheric shimmer bell floating over the pad
      if (activeVoices < SOFT_VOICE_CAP) {
        const shimmerPool = palette.shimmer || BIOME_PALETTES.loop.shimmer;
        const note = shimmerPool[chordIdx % shimmerPool.length];
        playTone({
          bus: calmBus,
          type: 'sine',
          time: t0 + 1.15,
          freq: midiToHz(note),
          duration: 2.35,
          level: 0.042,
          attack: 0.14,
          sustain: 0.35,
          priority: 0,
        });
      }
    } catch (_) {
      if (session) session.abort();
    }
  }

  // Schedule one 16th-note step across Calm Rhodes/Whistle + Battle Groove.
  function scheduleStep(t, stepNum) {
    const bar = Math.floor(stepNum / 16) % 16;
    const s = stepNum % 16;
    const phrase = bar % 4;
    const chord = CHORDS[phrase];
    const pocket = t + 0.01;

    // --- 1. CALM LAYER (warm Rhodes comping + subtle root anchor + whistle melody) ---
    if (bar !== 8 || s === 0) {
      const pattern = bar === 8 ? [[0, 12, 0.9]] : COMP_PATTERNS[(phrase + Math.floor(bar / 4)) % 4];
      for (let p = 0; p < pattern.length; p++) {
        const [step, length, accent] = pattern[p];
        if (s !== step || (bar === 15 && s >= 10)) continue;

        // Warm calm root anchor on downbeat
        if (s === 0) {
          playTone({
            bus: calmBus,
            type: 'sine',
            time: pocket,
            freq: midiToHz(chord.root + 12),
            duration: Math.min(2.2, length * STEP_SEC + 0.25),
            level: 0.11 * accent,
            attack: 0.02,
            sustain: 0.65,
            priority: 1,
          });
        }

        // Rhodes chord voicing (soft fundamental + biome-colored tine overtone)
        const notes = chord.comp;
        const maxChordNotes = activeVoices >= SOFT_VOICE_CAP ? 2 : notes.length;
        for (let v = 0; v < maxChordNotes; v++) {
          const hz = midiToHz(notes[v]);
          const tap = pocket + v * 0.004;
          const baseLvl = 0.052 * accent;
          playTone({
            bus: calmBus,
            type: 'sine',
            time: tap,
            freq: hz,
            duration: length * STEP_SEC + 0.14,
            level: baseLvl,
            attack: 0.01,
            sustain: 0.58,
            priority: 1,
          });
          if (v < 2 && palette.tineLevel > 0.05) {
            playTone({
              bus: calmBus,
              type: 'sine',
              time: tap,
              freq: hz * 2.005,
              duration: 0.16,
              level: baseLvl * palette.tineLevel,
              attack: 0.006,
              sustain: 0,
              priority: 0,
            });
          }
        }
      }
    }

    // Soft lyrical whistle call-and-response in calm exploration
    const whistleEvents = CALM_WHISTLE[bar];
    if (whistleEvents) {
      for (let w = 0; w < whistleEvents.length; w++) {
        const [step, note, length, from = note] = whistleEvents[w];
        if (s === step) {
          playTone({
            bus: calmBus,
            type: 'triangle',
            time: pocket,
            freq: midiToHz(note),
            fromFreq: midiToHz(from),
            duration: length * STEP_SEC,
            level: 0.068,
            attack: 0.022,
            sustain: 0.62,
            cutoff: 1220,
            priority: 0,
          });
        }
      }
    }

    // --- 2. BATTLE LAYER (only spawned when battleIntensity >= 0.025 to save CPU at calm) ---
    if (battleIntensity < 0.025) return;

    const fill = bar === 7 || bar === 15;

    // Tactical Kick Drum
    if (BATTLE_KICKS[phrase].includes(s) && !(fill && s === 15)) {
      const kick = ctx.createOscillator();
      kick.type = 'sine';
      const t0 = Math.max(ctx.currentTime, t);
      kick.frequency.setValueAtTime(safeFreq(152), t0);
      kick.frequency.exponentialRampToValueAtTime(safeFreq(54), t0 + 0.042);
      kick.frequency.exponentialRampToValueAtTime(safeFreq(43), t0 + 0.2);
      playVoice({
        bus: battleBus,
        source: kick,
        startTime: t0,
        duration: 0.30,
        level: s === 0 ? 0.36 : 0.30,
        attack: 0.003,
        sustain: 0,
        priority: 2,
      });
    }

    // Crisp Snare / Clap on 2 & 4
    if (s === 4 || s === 12) {
      playNoiseHit({
        bus: battleBus,
        time: t + 0.006,
        duration: 0.14,
        level: 0.19,
        cutoff: 1380,
        filterType: 'bandpass',
        filterQ: 1.1,
        priority: 1,
      });
      playTone({
        bus: battleBus,
        type: 'triangle',
        time: t + 0.004,
        freq: 185,
        fromFreq: 245,
        duration: 0.085,
        level: 0.09,
        attack: 0.003,
        sustain: 0,
        priority: 1,
      });
    }

    // Swung Hi-Hats & Tactical Fill Percussion
    if (fill && s >= 12) {
      if (s !== 13) {
        playNoiseHit({
          bus: battleBus,
          time: t,
          duration: 0.12,
          level: 0.11,
          cutoff: 880 + 110 * s,
          filterType: 'bandpass',
          filterQ: 1.3,
          priority: 0,
        });
      }
    } else if (s % 2 === 0) {
      const open = s === 14 && bar % 4 === 1;
      playNoiseHit({
        bus: battleBus,
        time: t,
        duration: open ? 0.24 : 0.075,
        level: (s % 4 ? 0.062 : 0.044) * (0.9 + Math.random() * 0.2),
        cutoff: 5600,
        filterType: 'highpass',
        priority: 0,
      });
    } else if (battleIntensity > 0.35 && s % 4 === 3) {
      playNoiseHit({
        bus: battleBus,
        time: t,
        duration: 0.06,
        level: 0.038 * battleIntensity,
        cutoff: 4800,
        filterType: 'highpass',
        priority: 0,
      });
    }

    // Driving Synth Bassline (locked to chord progression)
    const bassPhrase = BATTLE_BASS[phrase];
    for (let b = 0; b < bassPhrase.length; b++) {
      const [step, offset, length, from = offset] = bassPhrase[b];
      if (s !== step) continue;
      const targetHz = midiToHz(chord.root + offset);
      const startHz = midiToHz(chord.root + from);
      const bassCut = 420 + battleIntensity * 680;
      playTone({
        bus: battleBus,
        type: 'sawtooth',
        time: t,
        freq: targetHz,
        fromFreq: startHz,
        duration: length * STEP_SEC,
        level: 0.15,
        attack: 0.008,
        sustain: 0.48,
        cutoff: bassCut,
        priority: 2,
      });
      // Clean sub foundation
      playTone({
        bus: battleBus,
        type: 'sine',
        time: t,
        freq: targetHz,
        fromFreq: startHz,
        duration: length * STEP_SEC,
        level: 0.14,
        attack: 0.008,
        sustain: 0.55,
        priority: 1,
      });
    }

    // Tension Arpeggio Lead (smoothly enters above 0.25 battle intensity)
    if (battleIntensity > 0.25) {
      const leadScale = clamp((battleIntensity - 0.25) / 0.75, 0, 1);
      const leadEvents = BATTLE_LEAD[phrase];
      if (leadEvents) {
        for (let l = 0; l < leadEvents.length; l++) {
          const [step, note, length, from = note] = leadEvents[l];
          if (s !== step) continue;
          playTone({
            bus: battleBus,
            type: 'triangle',
            time: t,
            freq: midiToHz(note),
            fromFreq: midiToHz(from),
            duration: length * STEP_SEC,
            level: 0.082 * leadScale,
            attack: 0.008,
            sustain: 0.42,
            cutoff: palette.pulseCutoff,
            priority: 1,
          });
        }
      }
    }
  }

  // Click-free equal-power crossfade update for calmBus <-> battleBus + tone filters.
  // All targets strictly clamped >= MIN_RAMP (0.0001) to guarantee zero clicks or RangeErrors.
  function syncBusMix(now, force = false) {
    if (!ctx || !calmBus || !battleBus) return;
    if (!force && lastMixUpdateTime >= 0 && now - lastMixUpdateTime < 0.032) return;

    const theta = clamp(battleIntensity, 0, 1) * Math.PI * 0.5;
    const calmTarget = Math.max(MIN_RAMP, 0.30 + 0.70 * Math.cos(theta));
    const battleTarget = Math.max(MIN_RAMP, Math.sin(theta));
    const calmCutTarget = safeFreq(palette.calmCutoff * (1 - battleIntensity * 0.28));
    const battleCutTarget = safeFreq(380 + battleIntensity * 650 + battleIntensity * battleIntensity * 2600);

    if (force || Math.abs(calmTarget - lastCalmGain) > 0.0005) {
      calmBus.gain.setTargetAtTime(calmTarget, now, 0.11);
      lastCalmGain = calmTarget;
    }
    if (force || Math.abs(battleTarget - lastBattleGain) > 0.0005) {
      battleBus.gain.setTargetAtTime(battleTarget, now, 0.11);
      lastBattleGain = battleTarget;
    }
    if (calmFilter && (force || Math.abs(calmCutTarget - lastCalmCutoff) > 4)) {
      calmFilter.frequency.setTargetAtTime(calmCutTarget, now, 0.18);
      lastCalmCutoff = calmCutTarget;
    }
    if (battleFilter && (force || Math.abs(battleCutTarget - lastBattleCutoff) > 4)) {
      battleFilter.frequency.setTargetAtTime(battleCutTarget, now, 0.14);
      lastBattleCutoff = battleCutTarget;
    }
    lastMixUpdateTime = now;
  }

  const stepTime = (n) => epoch + (n + (n % 2) * 0.12) * STEP_SEC;

  function unlock() {
    if (!ensureContext()) return false;
    try {
      if (ctx.state === 'suspended' && typeof ctx.resume === 'function') {
        const res = ctx.resume();
        if (res && typeof res.catch === 'function') {
          res.catch(() => {});
        }
      }
      if (!started) {
        started = true;
        const now = ctx.currentTime;
        epoch = now + 0.04;
        nextStep = 0;
        nextPadTime = now + 0.04;
        syncBusMix(now, true);
        if (!muted && ctx.state === 'running') {
          scheduleCalmPad(nextPadTime, padChordIndex);
          padChordIndex = (padChordIndex + 1) % CHORDS.length;
          nextPadTime += PAD_INTERVAL_SEC;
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
        const current = clamp(masterGain.gain.value, 0, MASTER_LEVEL);
        masterGain.gain.cancelScheduledValues(now);
        masterGain.gain.setValueAtTime(Math.max(MIN_RAMP, current), now);
        if (muted) {
          masterGain.gain.exponentialRampToValueAtTime(MIN_RAMP, now + 0.04);
          masterGain.gain.linearRampToValueAtTime(0, now + 0.055);
        } else {
          masterGain.gain.linearRampToValueAtTime(MASTER_LEVEL, now + 0.055);
        }
      } catch (_) {
        masterGain.gain.value = muted ? 0 : MASTER_LEVEL;
      }
    }
  }

  function isMuted() {
    return muted;
  }

  function setBiome(biomeId) {
    if (biomeId && Object.prototype.hasOwnProperty.call(BIOME_PALETTES, biomeId)) {
      currentBiome = biomeId;
      palette = BIOME_PALETTES[biomeId];
      if (ctx && ctx.state === 'running') {
        syncBusMix(ctx.currentTime, true);
      }
    }
  }

  // Trigger or extend combat engagement state.
  function triggerBattle(holdSeconds = 6.5) {
    if (typeof holdSeconds === 'number' && Number.isFinite(holdSeconds) && holdSeconds > 0) {
      combatHoldTimer = Math.max(combatHoldTimer, clamp(holdSeconds, 0.25, 30));
    }
  }

  // Gently taper battle intensity after a combatant elimination.
  function onCombatantEliminated() {
    combatHoldTimer = Math.min(combatHoldTimer, 2.2);
  }

  function update(dt) {
    const step = Number.isFinite(dt) && dt > 0 ? Math.min(dt, 0.1) : 0;

    // Always advance intensity state smoothly even if paused/muted, so UI state stays coherent.
    if (combatHoldTimer > 0) {
      const active = Math.min(combatHoldTimer, step);
      combatHoldTimer = Math.max(0, combatHoldTimer - active);
      battleIntensity = clamp(battleIntensity + active * 1.35, 0, 1);
      const rest = step - active;
      if (rest > 0) {
        battleIntensity = clamp(battleIntensity - rest * 0.22, 0, 1);
      }
    } else if (battleIntensity > 0) {
      battleIntensity = clamp(battleIntensity - step * 0.22, 0, 1);
    }

    if (!ctx || ctx.state !== 'running') return;
    if (!started) {
      started = true;
      epoch = ctx.currentTime + 0.04;
      nextStep = 0;
      nextPadTime = ctx.currentTime + 0.04;
    }

    const now = ctx.currentTime;
    syncBusMix(now, false);

    if (muted) {
      // Keep audio clock synchronized while muted so unmuting never triggers catch-up bursts.
      const currentStep = Math.floor((now - epoch) / STEP_SEC);
      if (currentStep > nextStep) nextStep = currentStep;
      if (nextPadTime < now) nextPadTime = now + 0.06;
      return;
    }

    // Anti-catchup-burst guard after tab suspend or long pause.
    const minValidStep = Math.floor((now - epoch) / STEP_SEC);
    if (minValidStep > nextStep + MAX_STEPS_PER_UPDATE) {
      nextStep = minValidStep;
    }
    if (nextPadTime < now - 0.5) {
      nextPadTime = now + 0.04;
    }

    // Schedule overlapping atmospheric calm pads
    if (nextPadTime < now + LOOKAHEAD_SEC) {
      scheduleCalmPad(Math.max(now, nextPadTime), padChordIndex);
      padChordIndex = (padChordIndex + 1) % CHORDS.length;
      nextPadTime = Math.max(now + 0.04, nextPadTime) + PAD_INTERVAL_SEC;
    }

    // Schedule upcoming 16th-note steps within lookahead window (strictly capped per frame)
    let scheduled = 0;
    while (scheduled < MAX_STEPS_PER_UPDATE && stepTime(nextStep) < now + LOOKAHEAD_SEC) {
      const t = stepTime(nextStep);
      if (t >= now - 0.015) {
        scheduleStep(Math.max(now, t), nextStep);
      }
      nextStep += 1;
      scheduled += 1;
    }
  }

  function getState() {
    let mode = 'CALM';
    if (combatHoldTimer > 0 && battleIntensity > 0.2) mode = 'BATTLE';
    else if (battleIntensity > 0.05) mode = 'FADING';
    return {
      mode,
      battleIntensity,
      muted,
      started,
      biome: currentBiome,
      activeVoices,
    };
  }

  return {
    unlock,
    setMuted,
    isMuted,
    setBiome,
    triggerBattle,
    onCombatantEliminated,
    update,
    getState,
  };
}
