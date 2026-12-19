// Survival of the Damned — 100% Original Copyright-Free Procedural Adaptive Music Engine
// Zero external imports or copyrighted samples; synthesized live via WebAudio API.
// Calm atmospheric exploration layer crossfades smoothly into battle music on engagement,
// then gradually fades back to calm when combat ends or a combatant is eliminated.

export function createMusicEngine() {
  let ctx = null;
  let masterGain = null;
  let calmBus = null;
  let battleBus = null;
  let muted = false;
  let started = false;

  // Adaptive intensity state: 0 = calm, 1 = full battle
  let battleIntensity = 0;
  let combatHoldTimer = 0;
  let currentBiome = 'loop';
  let stepTimer = 0;
  let stepIndex = 0;
  let padTimer = 0;
  let chordIndex = 0;

  // D minor atmospheric chord voicings (Hz)
  const CALM_CHORDS = [
    [146.83, 220.0, 261.63, 329.63], // Dm9
    [116.54, 174.61, 220.0, 293.66], // Bbmaj7
    [130.81, 196.0, 246.94, 293.66], // C6/9
    [110.0, 164.81, 220.0, 261.63]   // Am7
  ];

  // Driving D minor battle bassline & arpeggio (16th-note grid at 128 BPM)
  const BATTLE_BASS = [
    73.42, 73.42, 0, 73.42, 87.31, 0, 82.41, 73.42,
    58.27, 58.27, 0, 58.27, 65.41, 0, 82.41, 65.41
  ];
  const BATTLE_LEAD = [
    293.66, 0, 349.23, 0, 440.0, 0, 392.0, 349.23,
    329.63, 0, 293.66, 0, 261.63, 0, 329.63, 0
  ];

  const BIOME_SHIMMER = {
    loop: [587.33, 659.25, 880.0],
    forest: [440.0, 523.25, 659.25],
    snow: [659.25, 880.0, 1046.5],
    desert: [587.33, 622.25, 880.0],
    wasteland: [293.66, 311.13, 440.0]
  };

  function ensureContext() {
    if (ctx) return true;
    if (typeof window === 'undefined') return false;
    const AudioCtx = window.AudioContext || window.webkitAudioContext;
    if (!AudioCtx) return false;
    try {
      ctx = new AudioCtx();
      masterGain = ctx.createGain();
      masterGain.gain.value = muted ? 0 : 0.24;
      masterGain.connect(ctx.destination);

      calmBus = ctx.createGain();
      calmBus.gain.value = 1.0;
      calmBus.connect(masterGain);

      battleBus = ctx.createGain();
      battleBus.gain.value = 0.0;
      battleBus.connect(masterGain);
      return true;
    } catch {
      return false;
    }
  }

  function unlock() {
    if (!ensureContext()) return;
    if (ctx.state === 'suspended') {
      ctx.resume().catch(() => {});
    }
    if (!started) {
      started = true;
      triggerCalmPad(CALM_CHORDS[0]);
    }
  }

  function setMuted(nextMuted) {
    muted = Boolean(nextMuted);
    if (ctx && masterGain) {
      masterGain.gain.setTargetAtTime(muted ? 0 : 0.24, ctx.currentTime, 0.08);
    }
  }

  function isMuted() {
    return muted;
  }

  function setBiome(biomeId) {
    if (biomeId && BIOME_SHIMMER[biomeId]) {
      currentBiome = biomeId;
    }
  }

  // Call when combat starts or continues (e.g. aggro, attack, grenade, hit)
  function triggerBattle(holdSeconds = 6.5) {
    combatHoldTimer = Math.max(combatHoldTimer, holdSeconds);
  }

  // Call when a combatant/player/mob is eliminated to let battle music gracefully taper down
  function onCombatantEliminated() {
    combatHoldTimer = Math.min(combatHoldTimer, 2.2);
  }

  function triggerCalmPad(freqs) {
    if (!ctx || !calmBus || ctx.state !== 'running') return;
    const now = ctx.currentTime;
    const dur = 5.4;

    const filter = ctx.createBiquadFilter();
    filter.type = 'lowpass';
    filter.frequency.setValueAtTime(420, now);
    filter.frequency.linearRampToValueAtTime(760, now + dur * 0.5);
    filter.frequency.linearRampToValueAtTime(380, now + dur);

    const env = ctx.createGain();
    env.gain.setValueAtTime(0.0001, now);
    env.gain.linearRampToValueAtTime(0.16, now + 1.4);
    env.gain.setValueAtTime(0.16, now + dur - 1.6);
    env.gain.exponentialRampToValueAtTime(0.0001, now + dur);

    filter.connect(env);
    env.connect(calmBus);

    freqs.forEach((f, idx) => {
      const osc = ctx.createOscillator();
      osc.type = idx === 0 ? 'triangle' : 'sine';
      osc.frequency.setValueAtTime(f * (1 + (idx - 1.5) * 0.0012), now);
      osc.connect(filter);
      osc.start(now);
      osc.stop(now + dur + 0.05);
      osc.onended = () => {
        try { osc.disconnect(); } catch {}
      };
    });

    // Occasional soft atmospheric chime
    const notes = BIOME_SHIMMER[currentBiome] || BIOME_SHIMMER.loop;
    const chimeFreq = notes[chordIndex % notes.length];
    const chimeOsc = ctx.createOscillator();
    const chimeGain = ctx.createGain();
    chimeOsc.type = 'sine';
    chimeOsc.frequency.setValueAtTime(chimeFreq, now + 1.2);
    chimeGain.gain.setValueAtTime(0.0001, now + 1.2);
    chimeGain.gain.linearRampToValueAtTime(0.055, now + 1.35);
    chimeGain.gain.exponentialRampToValueAtTime(0.0001, now + 3.4);
    chimeOsc.connect(chimeGain);
    chimeGain.connect(calmBus);
    chimeOsc.start(now + 1.2);
    chimeOsc.stop(now + 3.5);
    chimeOsc.onended = () => {
      try { chimeOsc.disconnect(); chimeGain.disconnect(); } catch {}
    };
  }

  function triggerBattleStep(idx) {
    if (!ctx || !battleBus || ctx.state !== 'running' || battleIntensity < 0.03) return;
    const now = ctx.currentTime;

    // 1. Tactical Kick on beats 0, 4, 8, 12
    if (idx % 4 === 0) {
      const kick = ctx.createOscillator();
      const kGain = ctx.createGain();
      kick.type = 'sine';
      kick.frequency.setValueAtTime(118, now);
      kick.frequency.exponentialRampToValueAtTime(38, now + 0.11);
      kGain.gain.setValueAtTime(0.28, now);
      kGain.gain.exponentialRampToValueAtTime(0.0001, now + 0.13);
      kick.connect(kGain);
      kGain.connect(battleBus);
      kick.start(now);
      kick.stop(now + 0.14);
      kick.onended = () => { try { kick.disconnect(); kGain.disconnect(); } catch {} };
    }

    // 2. Driving Synth Bassline
    const bassFreq = BATTLE_BASS[idx % BATTLE_BASS.length];
    if (bassFreq > 0) {
      const bass = ctx.createOscillator();
      const bFilt = ctx.createBiquadFilter();
      const bGain = ctx.createGain();
      bass.type = 'sawtooth';
      bass.frequency.setValueAtTime(bassFreq, now);
      bFilt.type = 'lowpass';
      bFilt.frequency.setValueAtTime(480 + battleIntensity * 520, now);
      bGain.gain.setValueAtTime(0.14, now);
      bGain.gain.exponentialRampToValueAtTime(0.0001, now + 0.16);
      bass.connect(bFilt);
      bFilt.connect(bGain);
      bGain.connect(battleBus);
      bass.start(now);
      bass.stop(now + 0.17);
      bass.onended = () => { try { bass.disconnect(); bFilt.disconnect(); bGain.disconnect(); } catch {} };
    }

    // 3. Dramatic Tension Arpeggio Lead
    const leadFreq = BATTLE_LEAD[idx % BATTLE_LEAD.length];
    if (leadFreq > 0 && battleIntensity > 0.25) {
      const lead = ctx.createOscillator();
      const lGain = ctx.createGain();
      lead.type = 'triangle';
      lead.frequency.setValueAtTime(leadFreq, now);
      lGain.gain.setValueAtTime(0.075, now);
      lGain.gain.exponentialRampToValueAtTime(0.0001, now + 0.18);
      lead.connect(lGain);
      lGain.connect(battleBus);
      lead.start(now);
      lead.stop(now + 0.19);
      lead.onended = () => { try { lead.disconnect(); lGain.disconnect(); } catch {} };
    }
  }

  function update(dt) {
    const step = Math.min(Math.max(Number.isFinite(dt) ? dt : 0, 0), 0.1);
    if (!started || !ctx || ctx.state !== 'running') return;

    // Crossfade logic: fast ramp-in on battle engagement, gradual 4.5s fade-out when battle ends
    if (combatHoldTimer > 0) {
      combatHoldTimer = Math.max(0, combatHoldTimer - step);
      battleIntensity = Math.min(1, battleIntensity + step * 1.45);
    } else {
      battleIntensity = Math.max(0, battleIntensity - step * 0.22); // ~4.5s gradual fade-out
    }

    const now = ctx.currentTime;
    calmBus.gain.setTargetAtTime(1.0 - battleIntensity * 0.68, now, 0.12);
    battleBus.gain.setTargetAtTime(battleIntensity, now, 0.12);

    // Calm atmospheric pad chord loop every 4.8s
    padTimer += step;
    if (padTimer >= 4.8) {
      padTimer -= 4.8;
      chordIndex = (chordIndex + 1) % CALM_CHORDS.length;
      triggerCalmPad(CALM_CHORDS[chordIndex]);
    }

    // Battle 16th-note sequencer at 128 BPM (~0.117s per step)
    stepTimer += step;
    const stepDur = 0.1171875;
    if (stepTimer >= stepDur) {
      stepTimer -= stepDur;
      triggerBattleStep(stepIndex);
      stepIndex = (stepIndex + 1) % 16;
    }
  }

  function getState() {
    let mode = 'CALM';
    if (combatHoldTimer > 0 && battleIntensity > 0.2) mode = 'BATTLE';
    else if (battleIntensity > 0.05) mode = 'FADING';
    return { mode, battleIntensity, muted, started };
  }

  return {
    unlock,
    setMuted,
    isMuted,
    setBiome,
    triggerBattle,
    onCombatantEliminated,
    update,
    getState
  };
}
