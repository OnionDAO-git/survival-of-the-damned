// "Night Circuit" — 16 bars, F# minor. One harmony per bar; pitches are MIDI notes.
const STEP = 60 / 92 / 4;
const hz = note => 440 * 2 ** ((note - 69) / 12);
const chords = [
  [30, [52, 57, 61, 68]], // F#m9
  [38, [54, 57, 61, 64]], // Dmaj9
  [33, [52, 56, 61, 64]], // Amaj7
  [28, [52, 56, 59, 61, 66]], // E6/9
];
// Rhodes tine level and pulse cutoff.
const colors = {
  loop: [0.22, 1300], forest: [0.15, 950], snow: [0.31, 1550],
  desert: [0.26, 1150], wasteland: [0.12, 800],
};

// [sixteenth, length in sixteenths, accent]
const comp = [
  [[0, 5, 1], [7, 1.6, 0.72], [10, 3, 0.84]],
  [[0, 3, 0.86], [6, 4, 1], [14, 1, 0.6]],
  [[0, 7, 1], [11, 2.5, 0.78]],
  [[2, 3, 0.95], [7, 1, 0.64], [10, 4, 0.9]],
];
const kicks = [[0, 3, 7, 10], [0, 6, 8, 11], [0, 7, 9, 14], [0, 3, 6, 10, 15]];
// [sixteenth, interval above root, length, optional slide from interval]
const bass = [
  [[0, 0, 5], [7, 7, 1.5], [10, 0, 3], [14, 12, 1.2, 7]],
  [[0, 0, 3.5], [6, -5, 1.5], [8, 0, 4.5]],
  [[0, 0, 5.5], [7, 12, 1.5], [9, 7, 3.5], [14, 0, 1.4]],
  [[0, 0, 4], [6, 7, 2], [10, 12, 3, 7], [15, 1, 0.8]],
];

// Call and response: [sixteenth, pitch, length, glide from pitch (whistle only)].
const hook = [[3, 66, 1], [5, 69, 0.7], [6, 73, 1.6], [10, 71, 0.8], [11, 69, 2]];
const pulse = {
  0: hook,
  2: [[6, 64, 1], [7, 68, 1], [10, 69, 2]],
  4: hook,
  6: [[2, 73, 1.5], [5, 71, 0.8], [6, 69, 1], [9, 64, 2]],
  9: [[10, 61, 1], [11, 64, 0.7], [13, 66, 1.5]],
  12: hook,
  14: [[3, 64, 1], [5, 68, 0.7], [6, 69, 1.6], [10, 73, 1], [13, 71, 1]],
};
const whistle = {
  1: [[2, 69, 4, 66], [7, 66, 2, 69], [10, 64, 3]],
  3: [[6, 68, 4, 64], [11, 66, 2.5, 68]],
  5: [[2, 73, 3, 69], [6, 69, 1.8], [9, 66, 4, 69]],
  7: [[0, 71, 4, 68], [6, 68, 3, 71]],
  10: [[3, 64, 5, 61], [10, 61, 3]],
  13: [[2, 69, 4, 66], [7, 66, 2, 69], [10, 64, 3]],
  15: [[1, 68, 4, 71], [6, 66, 2], [9, 64, 2, 66]],
};

export function createMusicEngine() {
  let ctx, master, noise;
  let muted = false, color = colors.loop;
  let hold = 0, battleIntensity = 0;
  let epoch = 0, next = 0;

  function unlock() {
    if (!ctx) {
      const Audio = globalThis.AudioContext || globalThis.webkitAudioContext;
      if (!Audio) return;
      try {
        ctx = new Audio();
      } catch {
        return;
      }
      master = ctx.createGain();
      master.gain.value = muted ? 0 : 0.18;
      master.connect(ctx.destination);
      noise = ctx.createBuffer(1, ctx.sampleRate, ctx.sampleRate);
      const data = noise.getChannelData(0);
      for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1;
      epoch = ctx.currentTime + 0.04;
    }
    if (ctx.state !== 'running') ctx.resume().catch(() => {});
  }

  function setMuted(value) {
    muted = Boolean(value);
    if (ctx) master.gain.setTargetAtTime(muted ? 0 : 0.18, ctx.currentTime, 0.012);
  }

  // Every one-shot owns its entire chain up to the shared master.
  function play(src, time, duration, level, attack, sustain, filter, cutoff) {
    let node = src;
    if (filter) {
      node = ctx.createBiquadFilter();
      node.type = filter;
      node.frequency.value = cutoff;
      src.connect(node);
    }
    const amp = ctx.createGain();
    node.connect(amp);
    amp.connect(master);
    const end = time + duration;
    amp.gain.setValueAtTime(0, time);
    amp.gain.linearRampToValueAtTime(level, time + attack);
    if (sustain) {
      amp.gain.linearRampToValueAtTime(level * sustain, end - Math.min(0.09, duration * 0.35));
    } else {
      amp.gain.exponentialRampToValueAtTime(level * 0.025, end - 0.01);
    }
    amp.gain.linearRampToValueAtTime(0, end);
    src.onended = () => {
      src.disconnect();
      if (node !== src) node.disconnect();
      amp.disconnect();
    };
    if (src.buffer) src.start(time, Math.random() * 0.5);
    else src.start(time);
    src.stop(end + 0.005);
  }

  function tone(type, time, freq, duration, level, from = freq, cutoff = 0) {
    const osc = ctx.createOscillator();
    osc.type = type;
    osc.frequency.setValueAtTime(from, time);
    if (from !== freq) {
      osc.frequency.exponentialRampToValueAtTime(freq, time + Math.min(0.105, duration / 3));
    }
    play(osc, time, duration, level, 0.009, type === 'square' ? 0.36 : 0.62,
      cutoff ? 'lowpass' : null, cutoff);
  }

  function hiss(time, duration, level, cutoff, filter = 'highpass') {
    const src = ctx.createBufferSource();
    src.buffer = noise;
    play(src, time, duration, level, 0.002, 0, filter, cutoff);
  }

  function drums(t, bar, s, phrase, intensity) {
    const fill = bar === 7 || bar === 15;
    if (kicks[phrase].includes(s) && !(fill && s === 15)) {
      const kick = ctx.createOscillator();
      kick.frequency.setValueAtTime(154, t);
      kick.frequency.exponentialRampToValueAtTime(54, t + 0.042);
      kick.frequency.exponentialRampToValueAtTime(43, t + 0.21);
      play(kick, t, 0.36, s === 0 ? 0.59 : 0.48, 0.003, 0, null);
    }
    if (s === 4 || s === 12) {
      hiss(t + 0.014, 0.052, 0.33, 1250, 'bandpass');
      hiss(t + 0.026, 0.064, 0.25, 1700, 'bandpass');
      hiss(t + 0.039, 0.29, 0.22, 1050, 'bandpass');
      tone('sine', t + 0.018, 184, 0.092, 0.064, 230);
    }
    if (fill && s >= 12) {
      if (s !== 13) hiss(t, 0.14, 0.15, 800 + 120 * s, 'bandpass');
    } else if (s % 2 === 0) {
      const open = s === 14 && bar % 4 === 1;
      hiss(t, open ? 0.32 : 0.093, (s % 4 ? 0.074 : 0.052) * (0.9 + Math.random() * 0.2), 5700);
    } else if (s === 5 || (s === 11 && bar % 2)) {
      hiss(t, 0.065, 0.028, 5100);
    }
    if (intensity > 0.02) {
      if (s % 4 === 3) hiss(t, 0.12, 0.06 * intensity, 4200);
      if (s === 6 || s === 13) {
        tone('triangle', t, s === 6 ? 340 : 270, 0.086, 0.082 * intensity, 470, 970);
      }
    }
  }

  function score(t, index) {
    const bar = Math.floor(index / 16) % 16, s = index % 16;
    const phrase = bar % 4;
    const [root, notes] = chords[phrase];
    const [tine, cutoff] = color;
    const i = battleIntensity;
    const pocket = t + 0.011;
    // Strip back to keys for the bridge, then bring the kit back under the answer.
    if (bar !== 8 && (bar !== 9 || s >= 8)) drums(t, bar, s, phrase, i);
    if (bar !== 8 || s === 0) {
      for (const [step, offset, length, from = offset] of bass[phrase]) {
        if (s !== step || (bar === 15 && s === 15)) continue;
        const f = hz(root + offset), start = hz(root + from);
        tone('sine', pocket, f, length * STEP, 0.255, start);
        tone('triangle', pocket, f * 2, length * STEP, 0.065, start * 2, 310);
      }
    }
    const pattern = bar === 8 ? [[0, 14, 1]] : comp[(phrase + Math.floor(bar / 4)) % 4];
    for (const [step, length, accent] of pattern) {
      if (s !== step || (bar === 15 && s >= 10)) continue;
      notes.forEach((note, voice) => {
        const f = hz(note), tap = pocket + voice * 0.004;
        const level = 0.075 * accent * (1 - i * 0.13);
        tone('sine', tap, f, length * STEP + 0.12, level);
        tone('sine', tap, f * 2.006, 0.17, level * tine);
      });
    }
    for (const [step, note, length] of pulse[bar] ?? []) {
      if (s === step) tone('square', t, hz(note), length * STEP, 0.056, hz(note), cutoff);
    }
    for (const [step, note, length, from = note] of whistle[bar] ?? []) {
      if (s === step) tone('triangle', pocket, hz(note), length * STEP, 0.092, hz(from), 1220);
    }
    if (i > 0.02 && (s === 14 || s === 15) && bar !== 15) {
      const f = hz(notes[s === 14 ? 2 : 1]);
      tone('square', t, f, 0.105, 0.047 * i, f, cutoff);
    }
  }

  // Delay odd sixteenths by 12% of a step (56:44 swing). Keep the grid
  // anchored to the audio clock even when frames or entire bars are missed.
  const when = n => epoch + (n + (n % 2) * 0.12) * STEP;
  function update(dt) {
    if (ctx?.state !== 'running') return;
    const elapsed = Number.isFinite(dt) ? Math.max(0, dt) : 0;
    const active = Math.min(hold, elapsed);
    hold -= active;
    battleIntensity = Math.max(0, Math.min(1, battleIntensity + active * 1.45)
      - (elapsed - active) * 0.22);
    if (muted) return;
    const now = ctx.currentTime;
    next = Math.max(next, Math.floor((now - epoch) / STEP));
    while (when(next) < now + 0.18) {
      const t = when(next);
      if (t >= now) score(t, next);
      next++;
    }
  }

  return {
    unlock, setMuted, isMuted: () => muted, update,
    setBiome(id) {
      if (Object.hasOwn(colors, id)) color = colors[id];
    },
    triggerBattle(seconds = 6.5) {
      if (Number.isFinite(seconds)) hold = Math.max(hold, seconds);
    },
    onCombatantEliminated() { hold = Math.min(hold, 2.2); },
    getState() {
      const mode = hold > 0 && battleIntensity > 0.2 ? 'BATTLE'
        : battleIntensity > 0.05 ? 'FADING' : 'CALM';
      return { mode, battleIntensity, muted, started: Boolean(ctx) };
    },
  };
}
