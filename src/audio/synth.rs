//! Procedural sound synthesis: every sound effect is generated in code at startup.

use std::f32::consts::{PI, TAU};

use sotd_shared::rng::SplitMix64;
use sotd_shared::weapons::WeaponKind;

use super::wav::SAMPLE_RATE;

const SR: f32 = SAMPLE_RATE as f32;

/// Every synthesized sound. `ALL` order = index into the clip table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    ShotPistol,
    ShotSmg,
    ShotRifle,
    ShotShotgun,
    ShotSniper,
    HitTick,
    HitHeadshot,
    HitKill,
    FootstepA,
    FootstepB,
    Pickup,
    Reload,
    Equip,
    Medkit,
    Jump,
    Land,
    ZoneDrone,
    ZoneChime,
    MatchHorn,
    DeathSting,
    VictorySting,
    FootstepSprintA,
    FootstepSprintB,
}

impl Sfx {
    pub const ALL: [Sfx; 23] = [
        Sfx::ShotPistol,
        Sfx::ShotSmg,
        Sfx::ShotRifle,
        Sfx::ShotShotgun,
        Sfx::ShotSniper,
        Sfx::HitTick,
        Sfx::HitHeadshot,
        Sfx::HitKill,
        Sfx::FootstepA,
        Sfx::FootstepB,
        Sfx::Pickup,
        Sfx::Reload,
        Sfx::Equip,
        Sfx::Medkit,
        Sfx::Jump,
        Sfx::Land,
        Sfx::ZoneDrone,
        Sfx::ZoneChime,
        Sfx::MatchHorn,
        Sfx::DeathSting,
        Sfx::VictorySting,
        Sfx::FootstepSprintA,
        Sfx::FootstepSprintB,
    ];

    pub fn shot(weapon: WeaponKind) -> Sfx {
        match weapon {
            WeaponKind::Pistol => Sfx::ShotPistol,
            WeaponKind::CompoundBow => Sfx::Equip, // on_shot suppresses bow reports entirely.
            WeaponKind::Smg => Sfx::ShotSmg,
            WeaponKind::Rifle | WeaponKind::TacticalDmr | WeaponKind::IncendiaryHeavy => Sfx::ShotRifle,
            WeaponKind::Shotgun | WeaponKind::HeavyShotgun | WeaponKind::RocketLauncher => Sfx::ShotShotgun,
            WeaponKind::Sniper | WeaponKind::RailSniper => Sfx::ShotSniper,
        }
    }

    pub fn is_shot(self) -> bool {
        matches!(self, Sfx::ShotPistol | Sfx::ShotSmg | Sfx::ShotRifle | Sfx::ShotShotgun | Sfx::ShotSniper)
    }

    pub fn name(self) -> &'static str {
        match self {
            Sfx::ShotPistol => "shot_pistol",
            Sfx::ShotSmg => "shot_smg",
            Sfx::ShotRifle => "shot_rifle",
            Sfx::ShotShotgun => "shot_shotgun",
            Sfx::ShotSniper => "shot_sniper",
            Sfx::HitTick => "hit_tick",
            Sfx::HitHeadshot => "hit_headshot",
            Sfx::HitKill => "hit_kill",
            Sfx::FootstepA => "footstep_a",
            Sfx::FootstepB => "footstep_b",
            Sfx::FootstepSprintA => "footstep_sprint_a",
            Sfx::FootstepSprintB => "footstep_sprint_b",
            Sfx::Pickup => "pickup",
            Sfx::Reload => "reload",
            Sfx::Equip => "equip",
            Sfx::Medkit => "medkit",
            Sfx::Jump => "jump",
            Sfx::Land => "land",
            Sfx::ZoneDrone => "zone_drone",
            Sfx::ZoneChime => "zone_chime",
            Sfx::MatchHorn => "match_horn",
            Sfx::DeathSting => "death_sting",
            Sfx::VictorySting => "victory_sting",
        }
    }

    /// Synthesizes the mono samples for this sound, normalized to its target peak.
    pub fn synthesize(self) -> Vec<f32> {
        let mut rng = SplitMix64::new(0x50D0_0000 ^ self as u64 * 0x9E37);
        let r = &mut rng;
        match self {
            Sfx::ShotPistol => gunshot(r, &Gun { len: 0.5, crack_hp: 1200.0, crack_tau: 0.012, body_lp: 3000.0, body_tau: 0.045, body: 0.6, thump: (180.0, 70.0, 0.04, 0.7), tail: (800.0, 0.15, 0.15), echoes: &[], peak: 0.9 }),
            Sfx::ShotSmg => gunshot(r, &Gun { len: 0.28, crack_hp: 2000.0, crack_tau: 0.006, body_lp: 4000.0, body_tau: 0.025, body: 0.55, thump: (220.0, 110.0, 0.02, 0.4), tail: (1000.0, 0.06, 0.08), echoes: &[], peak: 0.75 }),
            Sfx::ShotRifle => gunshot(r, &Gun { len: 1.0, crack_hp: 1000.0, crack_tau: 0.01, body_lp: 2500.0, body_tau: 0.06, body: 0.7, thump: (140.0, 55.0, 0.06, 0.9), tail: (600.0, 0.3, 0.25), echoes: &[(0.12, 0.25)], peak: 0.92 }),
            Sfx::ShotShotgun => gunshot(r, &Gun { len: 1.1, crack_hp: 800.0, crack_tau: 0.015, body_lp: 1800.0, body_tau: 0.08, body: 0.9, thump: (90.0, 40.0, 0.12, 1.1), tail: (400.0, 0.35, 0.3), echoes: &[(0.18, 0.15)], peak: 0.95 }),
            Sfx::ShotSniper => gunshot(r, &Gun { len: 2.6, crack_hp: 1500.0, crack_tau: 0.008, body_lp: 2000.0, body_tau: 0.08, body: 0.75, thump: (110.0, 40.0, 0.1, 1.0), tail: (500.0, 0.7, 0.3), echoes: &[(0.25, 0.35), (0.55, 0.2), (0.9, 0.1)], peak: 0.95 }),
            Sfx::HitTick => {
                let mut b = buf(0.07);
                tone(&mut b, 0.0, 0.07, 2600.0, &[1.0, 0.0, 0.3], 0.0005, 0.012);
                add_noise(&mut b, r, 0.0, 0.01, 3000.0, None, 0.002, 0.2);
                normalize(b, 0.55)
            }
            Sfx::HitHeadshot => {
                let mut b = buf(0.5);
                tone(&mut b, 0.0, 0.5, 1320.0, &[1.0, 0.25, 0.1], 0.001, 0.1);
                tone(&mut b, 0.075, 0.425, 1760.0, &[1.0, 0.25, 0.1], 0.001, 0.13);
                normalize(b, 0.65)
            }
            Sfx::HitKill => {
                let mut b = buf(0.4);
                sweep(&mut b, 0.0, 0.4, 160.0, 55.0, 0.08, 0.002, 0.09, 1.0);
                add_noise(&mut b, r, 0.0, 0.1, 0.0, Some(600.0), 0.03, 0.5);
                tone(&mut b, 0.0, 0.05, 900.0, &[1.0], 0.0005, 0.01);
                soft_clip(&mut b, 1.5);
                normalize(b, 0.85)
            }
            // Crisp, soft walking footsteps: warm bandpassed sole contact + light grit, minimal low thump.
            Sfx::FootstepA | Sfx::FootstepB => {
                let pitch = if self == Sfx::FootstepA { 1.03 } else { 0.96 };
                footstep(
                    r,
                    &Step {
                        len: 0.075,
                        pitch,
                        body: (200.0, 1050.0, 0.015, 0.85),
                        grit: (0.002, 0.055, 1150.0, 3800.0, 0.010, 0.45),
                        weight: (115.0, 68.0, 0.012, 0.16),
                        attack: 0.0025,
                        peak: 0.30,
                    },
                )
            }
            // Shorter, softer, higher-cut sprinting footsteps so rapid steps stay crisp and never thud.
            Sfx::FootstepSprintA | Sfx::FootstepSprintB => {
                let pitch = if self == Sfx::FootstepSprintA { 1.04 } else { 0.97 };
                footstep(
                    r,
                    &Step {
                        len: 0.050,
                        pitch,
                        body: (360.0, 1650.0, 0.0095, 0.80),
                        grit: (0.0015, 0.038, 1650.0, 4600.0, 0.0075, 0.52),
                        weight: (145.0, 96.0, 0.0075, 0.08),
                        attack: 0.002,
                        peak: 0.24,
                    },
                )
            }
            Sfx::Pickup => {
                let mut b = buf(0.45);
                tone(&mut b, 0.0, 0.3, 880.0, &[1.0, 0.2, 0.05], 0.002, 0.1);
                tone(&mut b, 0.06, 0.39, 1318.5, &[1.0, 0.2, 0.05], 0.002, 0.14);
                normalize(b, 0.55)
            }
            Sfx::Reload => {
                let mut b = buf(0.5);
                // Mag out: light click.
                add_noise(&mut b, r, 0.0, 0.03, 1500.0, None, 0.004, 0.7);
                tone(&mut b, 0.0, 0.03, 1800.0, &[1.0, 0.0, 0.4], 0.0003, 0.006);
                // Mag in / charge: heavier clack 0.3 s later.
                add_noise(&mut b, r, 0.3, 0.05, 800.0, None, 0.006, 0.9);
                tone(&mut b, 0.3, 0.05, 1100.0, &[1.0, 0.0, 0.3], 0.0003, 0.008);
                sweep(&mut b, 0.3, 0.06, 320.0, 200.0, 0.012, 0.0005, 0.012, 0.6);
                normalize(b, 0.7)
            }
            Sfx::Equip => {
                let mut b = buf(0.12);
                add_noise(&mut b, r, 0.0, 0.04, 1200.0, None, 0.005, 0.8);
                tone(&mut b, 0.0, 0.04, 1400.0, &[1.0], 0.0003, 0.007);
                add_noise(&mut b, r, 0.05, 0.05, 900.0, None, 0.006, 0.5);
                normalize(b, 0.45)
            }
            Sfx::Medkit => {
                let len = 0.75;
                let mut b = buf(len);
                let (mut p1, mut p2) = (0.0f32, 0.0f32);
                let f_step = 2f32.powf(1.0 / (len * SR));
                let mut base_f = 400.0f32;
                let inv_len = 1.0 / len;
                for (i, s) in b.iter_mut().enumerate() {
                    let t = i as f32 / SR;
                    let u = t * inv_len;
                    let f = base_f * (1.0 + 0.004 * (TAU * 6.0 * t).sin());
                    base_f *= f_step;
                    p1 += TAU * f / SR;
                    p2 += TAU * f * 1.5 / SR;
                    if p1 >= TAU {
                        p1 -= TAU;
                    }
                    if p2 >= TAU {
                        p2 -= TAU;
                    }
                    let env = (PI * u).sin().powf(1.5);
                    *s += env * (p1.sin() + 0.35 * p2.sin() + 0.1 * (2.0 * p1).sin());
                }
                normalize(b, 0.45)
            }
            Sfx::Jump => {
                let mut b = buf(0.2);
                add_noise(&mut b, r, 0.0, 0.15, 0.0, Some(600.0), 0.03, 1.0);
                sweep(&mut b, 0.0, 0.15, 120.0, 165.0, 0.04, 0.004, 0.04, 0.5);
                normalize(b, 0.4)
            }
            Sfx::Land => {
                let mut b = buf(0.3);
                sweep(&mut b, 0.0, 0.3, 100.0, 45.0, 0.07, 0.001, 0.06, 1.0);
                add_noise(&mut b, r, 0.0, 0.2, 0.0, Some(500.0), 0.04, 0.8);
                add_noise(&mut b, r, 0.0, 0.06, 2000.0, None, 0.01, 0.1);
                soft_clip(&mut b, 1.3);
                normalize(b, 0.65)
            }
            Sfx::ZoneDrone => zone_drone(r),
            Sfx::ZoneChime => {
                let mut b = buf(0.9);
                tone(&mut b, 0.0, 0.9, 523.25, &[1.0, 0.045], 0.045, 0.17);
                tone(&mut b, 0.12, 0.78, 392.0, &[0.65, 0.035], 0.055, 0.16);
                normalize(b, 0.28)
            }
            Sfx::MatchHorn => {
                let mut b = buf(1.7);
                horn(&mut b, 0.0, 1.5, 110.0, 1.0);
                horn(&mut b, 0.0, 1.5, 164.8, 0.7);
                horn(&mut b, 0.0, 1.5, 220.0, 0.4);
                normalize(b, 0.7)
            }
            Sfx::DeathSting => {
                let mut b = buf(2.0);
                let notes = [(0.0, 440.0, 0.4), (0.22, 349.2, 0.4), (0.44, 293.7, 0.45), (0.66, 220.0, 1.3)];
                for (start, f, dur) in notes {
                    tone(&mut b, start, dur, f, &[1.0, 0.0, 0.11, 0.0, 0.04], 0.01, dur * 0.45);
                }
                sweep(&mut b, 0.66, 0.8, 110.0, 50.0, 0.2, 0.005, 0.25, 0.6);
                normalize(b, 0.7)
            }
            Sfx::VictorySting => {
                let mut b = buf(2.2);
                let arp = [(0.0, 523.25), (0.12, 659.25), (0.24, 783.99), (0.36, 1046.5)];
                for (start, f) in arp {
                    tone(&mut b, start, 0.35, f, &[1.0, 0.3, 0.1], 0.004, 0.12);
                }
                for f in [523.25, 659.25, 783.99, 1046.5] {
                    tone(&mut b, 0.5, 1.7, f, &[1.0, 0.3, 0.1, 0.05], 0.03, 0.6);
                }
                normalize(b, 0.7)
            }
        }
    }
}

fn buf(secs: f32) -> Vec<f32> {
    vec![0.0; (secs * SR) as usize]
}

fn idx(t: f32) -> usize {
    (t * SR) as usize
}

fn noise(r: &mut SplitMix64) -> f32 {
    r.next_f32() * 2.0 - 1.0
}

/// One-pole lowpass coefficient for `cutoff` Hz.
fn one_pole(cutoff: f32) -> f32 {
    1.0 - (-TAU * cutoff / SR).exp()
}

/// Adds a noise burst filtered by an optional highpass and/or lowpass (one-pole, two stages).
#[allow(clippy::too_many_arguments)]
fn add_noise(b: &mut [f32], r: &mut SplitMix64, start: f32, dur: f32, hp: f32, lp: Option<f32>, tau: f32, gain: f32) {
    add_noise_attack(b, r, start, dur, hp, lp, 0.0005, tau, gain);
}

#[allow(clippy::too_many_arguments)]
fn add_noise_attack(
    b: &mut [f32],
    r: &mut SplitMix64,
    start: f32,
    dur: f32,
    hp: f32,
    lp: Option<f32>,
    attack: f32,
    tau: f32,
    gain: f32,
) {
    let s0 = idx(start);
    if s0 >= b.len() {
        return;
    }
    let n = idx(dur).min(b.len() - s0);
    if n == 0 {
        return;
    }
    let (hp_a, lp_a) = (one_pole(hp.max(1.0)), lp.map(one_pole));
    let (mut h1, mut h2, mut l1, mut l2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let attack_n = (attack * SR).max(0.0);
    let decay_step = (-1.0 / (tau * SR)).exp();
    let mut decay = 1.0f32;
    let rel_len = (n / 4).min(idx(0.004)).max(1);
    let rel_start = n - rel_len;
    for (i, out) in b[s0..s0 + n].iter_mut().enumerate() {
        let if32 = i as f32;
        if decay < 1e-6 && if32 >= attack_n {
            break;
        }
        let mut x = noise(r);
        if hp > 0.0 {
            h1 += hp_a * (x - h1);
            x -= h1;
            h2 += hp_a * (x - h2);
            x -= h2;
        }
        if let Some(a) = lp_a {
            l1 += a * (x - l1);
            l2 += a * (l1 - l2);
            x = l2 * 1.8;
        }
        let atk = if attack_n > 0.0 && if32 < attack_n { if32 / attack_n } else { 1.0 };
        let rel = if i >= rel_start { (n - i) as f32 / rel_len as f32 } else { 1.0 };
        *out += x * gain * atk * decay * rel;
        decay *= decay_step;
    }
}

/// Adds an additive tone with harmonic amplitudes `harm[k]` for harmonic k+1.
fn tone(b: &mut [f32], start: f32, dur: f32, freq: f32, harm: &[f32], attack: f32, tau: f32) {
    let s0 = idx(start);
    if s0 >= b.len() {
        return;
    }
    let n = idx(dur).min(b.len() - s0);
    if n == 0 {
        return;
    }
    let attack_n = (attack * SR).max(0.0);
    let decay_step = (-1.0 / (tau * SR)).exp();
    let mut decay = 1.0f32;
    let rel_len = (0.01 * SR).min(n as f32).max(1.0);
    let rel_start = n.saturating_sub(rel_len as usize);
    let dph = TAU * freq / SR;
    let mut ph = 0.0f32;
    for (i, out) in b[s0..s0 + n].iter_mut().enumerate() {
        let if32 = i as f32;
        if decay < 1e-6 && if32 >= attack_n {
            break;
        }
        let mut v = 0.0;
        for (k, &h) in harm.iter().enumerate() {
            if h != 0.0 {
                v += h * (ph * (k + 1) as f32).sin();
            }
        }
        let atk = if attack_n > 0.0 && if32 < attack_n { if32 / attack_n } else { 1.0 };
        let rel = if i >= rel_start { (n - i) as f32 / rel_len } else { 1.0 };
        *out += v * atk * decay * rel;
        decay *= decay_step;
        ph += dph;
        if ph >= TAU {
            ph -= TAU;
        }
    }
}

/// Adds a sine whose frequency glides exponentially from `f0` to `f1` with time constant `glide`.
#[allow(clippy::too_many_arguments)]
fn sweep(b: &mut [f32], start: f32, dur: f32, f0: f32, f1: f32, glide: f32, attack: f32, tau: f32, gain: f32) {
    let s0 = idx(start);
    if s0 >= b.len() {
        return;
    }
    let n = idx(dur).min(b.len() - s0);
    if n == 0 {
        return;
    }
    let attack_n = (attack * SR).max(0.0);
    let glide_step = (-1.0 / (glide * SR)).exp();
    let decay_step = (-1.0 / (tau * SR)).exp();
    let mut glide_env = 1.0f32;
    let mut decay = 1.0f32;
    let df = f0 - f1;
    let rel_len = (n / 4).min(idx(0.004)).max(1);
    let rel_start = n - rel_len;
    let mut ph = 0.0f32;
    for (i, out) in b[s0..s0 + n].iter_mut().enumerate() {
        let if32 = i as f32;
        if decay < 1e-6 && if32 >= attack_n {
            break;
        }
        let f = f1 + df * glide_env;
        ph += TAU * f / SR;
        if ph >= TAU {
            ph -= TAU;
        }
        let atk = if attack_n > 0.0 && if32 < attack_n { if32 / attack_n } else { 1.0 };
        let rel = if i >= rel_start { (n - i) as f32 / rel_len as f32 } else { 1.0 };
        *out += gain * ph.sin() * atk * decay * rel;
        glide_env *= glide_step;
        if glide_env < 1e-7 {
            glide_env = 0.0;
        }
        decay *= decay_step;
    }
}

/// Brass-like horn: band-limited sawtooth with slow attack, vibrato and release.
fn horn(b: &mut [f32], start: f32, dur: f32, freq: f32, gain: f32) {
    const HORN_WEIGHTS: [f32; 10] = [
        (1.0 - 1.0 / 12.0) / 1.0,
        (1.0 - 2.0 / 12.0) / 2.0,
        (1.0 - 3.0 / 12.0) / 3.0,
        (1.0 - 4.0 / 12.0) / 4.0,
        (1.0 - 5.0 / 12.0) / 5.0,
        (1.0 - 6.0 / 12.0) / 6.0,
        (1.0 - 7.0 / 12.0) / 7.0,
        (1.0 - 8.0 / 12.0) / 8.0,
        (1.0 - 9.0 / 12.0) / 9.0,
        (1.0 - 10.0 / 12.0) / 10.0,
    ];
    let s0 = idx(start);
    if s0 >= b.len() {
        return;
    }
    let n = idx(dur).min(b.len() - s0);
    let mut ph = 0.0f32;
    for (i, out) in b[s0..s0 + n].iter_mut().enumerate() {
        let t = i as f32 / SR;
        let f = freq * (1.0 + 0.006 * (TAU * 5.0 * t).sin() * (t / 0.4).min(1.0));
        ph += TAU * f / SR;
        if ph >= TAU {
            ph -= TAU;
        }
        // Angle-addition recurrence computes all 10 harmonics from one sin_cos call.
        let (s1, c1) = ph.sin_cos();
        let two_c = 2.0 * c1;
        let mut s_prev = 0.0f32;
        let mut s_curr = s1;
        let mut v = s_curr * HORN_WEIGHTS[0];
        for &w in &HORN_WEIGHTS[1..] {
            let s_next = two_c * s_curr - s_prev;
            s_prev = s_curr;
            s_curr = s_next;
            v += s_curr * w;
        }
        let a = (t / 0.08).min(1.0);
        let r = ((dur - t) / 0.35).clamp(0.0, 1.0);
        *out += gain * v * a * r;
    }
}

fn soft_clip(b: &mut [f32], drive: f32) {
    for s in b.iter_mut() {
        *s = (*s * drive).tanh();
    }
}

fn normalize(mut b: Vec<f32>, peak: f32) -> Vec<f32> {
    let max = b.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if max > 1e-6 {
        let k = peak / max;
        b.iter_mut().for_each(|s| *s *= k);
    }
    b
}

/// Parameters for a crisp, soft footstep burst.
struct Step {
    len: f32,
    pitch: f32,
    /// Bandpass sole body: (hp Hz, lp Hz, decay tau, gain)
    body: (f32, f32, f32, f32),
    /// Upper-mid crisp grit/brush: (start s, dur s, hp Hz, lp Hz, decay tau, gain)
    grit: (f32, f32, f32, f32, f32, f32),
    /// Subtle low-end ground weight: (f0 Hz, f1 Hz, decay tau, gain)
    weight: (f32, f32, f32, f32),
    attack: f32,
    peak: f32,
}

fn footstep(r: &mut SplitMix64, s: &Step) -> Vec<f32> {
    let mut b = buf(s.len);
    let (body_hp, body_lp, body_tau, body_gain) = s.body;
    add_noise_attack(
        &mut b,
        r,
        0.0,
        s.len,
        body_hp * s.pitch,
        Some(body_lp * s.pitch),
        s.attack,
        body_tau,
        body_gain,
    );
    let (grit_start, grit_dur, grit_hp, grit_lp, grit_tau, grit_gain) = s.grit;
    add_noise_attack(
        &mut b,
        r,
        grit_start,
        grit_dur,
        grit_hp * s.pitch,
        Some(grit_lp * s.pitch),
        s.attack * 0.8,
        grit_tau,
        grit_gain,
    );
    let (f0, f1, w_tau, w_gain) = s.weight;
    sweep(&mut b, 0.0, s.len, f0 * s.pitch, f1 * s.pitch, w_tau * 0.9, s.attack, w_tau, w_gain);
    // Remove residual DC offset before edge tapering so waveform starts & ends cleanly at zero.
    let mean = b.iter().sum::<f32>() / b.len().max(1) as f32;
    for sample in &mut b {
        *sample -= mean;
    }
    let fade_in = idx(0.0015).min(b.len() / 8).max(1);
    for (i, sample) in b[..fade_in].iter_mut().enumerate() {
        *sample *= i as f32 / fade_in as f32;
    }
    let fade_out = idx(0.006).min(b.len() / 4).max(1);
    let n = b.len();
    for i in 0..fade_out {
        b[n - 1 - i] *= i as f32 / fade_out as f32;
    }
    normalize(b, s.peak)
}

/// Parameters for a layered gunshot.
struct Gun {
    len: f32,
    crack_hp: f32,
    crack_tau: f32,
    body_lp: f32,
    body_tau: f32,
    body: f32,
    /// (start Hz, end Hz, decay tau, gain)
    thump: (f32, f32, f32, f32),
    /// (lowpass Hz, decay tau, gain)
    tail: (f32, f32, f32),
    /// (delay s, gain) lowpassed echoes of the dry signal.
    echoes: &'static [(f32, f32)],
    peak: f32,
}

fn gunshot(r: &mut SplitMix64, g: &Gun) -> Vec<f32> {
    let mut b = buf(g.len);
    add_noise(&mut b, r, 0.0, g.len, g.crack_hp, None, g.crack_tau, 1.2);
    add_noise(&mut b, r, 0.0, g.len, 0.0, Some(g.body_lp), g.body_tau, g.body);
    let (f0, f1, tau, gain) = g.thump;
    sweep(&mut b, 0.0, g.len, f0, f1, tau * 0.6, 0.0005, tau, gain);
    soft_clip(&mut b, 1.6);
    let (tail_lp, tail_tau, tail_gain) = g.tail;
    add_noise(&mut b, r, 0.004, g.len, 0.0, Some(tail_lp), tail_tau, tail_gain);
    if !g.echoes.is_empty() {
        let min_d = g.echoes.iter().map(|&(delay, _)| idx(delay)).min().unwrap_or(0);
        if min_d < b.len() {
            // Filter the dry signal once and reuse across all echo taps.
            let lp_len = b.len() - min_d;
            let a = one_pole(1200.0);
            let mut lp = 0.0f32;
            let mut dry_lp = Vec::with_capacity(lp_len);
            for &s in &b[..lp_len] {
                lp += a * (s - lp);
                dry_lp.push(lp);
            }
            for &(delay, gain) in g.echoes {
                let d = idx(delay);
                for i in d..b.len() {
                    b[i] += dry_lp[i - d] * gain;
                }
            }
        }
    }
    // Fade the last 5% so long tails end cleanly.
    let n = b.len();
    let fade = n / 20;
    for i in 0..fade {
        b[n - 1 - i] *= i as f32 / fade as f32;
    }
    normalize(b, g.peak)
}

/// Seamless 6 s loop: low filtered wind.
fn zone_drone(r: &mut SplitMix64) -> Vec<f32> {
    let len = 6.0;
    let n = idx(len);
    let fade = idx(0.5);
    let (a1, a2) = (one_pole(140.0), one_pole(380.0));
    let (mut l1, mut l2, mut m1, mut m2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    // Stream directly into a single output buffer, then crossfade the tail into the loop start.
    // mi + 0.15 * lo = (m2 - l2) + 0.15 * l2 = m2 - 0.85 * l2.
    let mut b = Vec::with_capacity(n);
    for _ in 0..n {
        let x = noise(r);
        l1 += a1 * (x - l1);
        l2 += a1 * (l1 - l2);
        m1 += a2 * (x - m1);
        m2 += a2 * (m1 - m2);
        b.push(m2 - 0.85 * l2);
    }
    let inv_fade = 1.0 / fade as f32;
    for i in 0..fade {
        let x = noise(r);
        l1 += a1 * (x - l1);
        l2 += a1 * (l1 - l2);
        m1 += a2 * (x - m1);
        m2 += a2 * (m1 - m2);
        let tail = m2 - 0.85 * l2;
        let w = i as f32 * inv_fade;
        b[i] = b[i] * w + tail * (1.0 - w);
    }
    normalize(b, 0.32)
}

pub fn peak_rms(b: &[f32]) -> (f32, f32) {
    let peak = b.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let rms = (b.iter().map(|s| s * s).sum::<f32>() / b.len().max(1) as f32).sqrt();
    (peak, rms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_sounds_are_finite_nonempty_and_within_range() {
        for sfx in Sfx::ALL {
            let b = sfx.synthesize();
            assert!(!b.is_empty(), "{}", sfx.name());
            assert!(b.iter().all(|s| s.is_finite()), "{}", sfx.name());
            let (peak, rms) = peak_rms(&b);
            println!("{:<18} {:>5.2}s peak {:.3} ({:>6.1} dBFS) rms {:.3} ({:>6.1} dBFS)", sfx.name(), b.len() as f32 / SR, peak, 20.0 * peak.log10(), rms, 20.0 * rms.log10());
            assert!(peak <= 1.0 && peak > 0.1, "{} peak {peak}", sfx.name());
            assert!(rms > 0.005, "{} rms {rms}", sfx.name());
        }
    }

    #[test]
    fn all_index_matches_discriminant() {
        for (i, sfx) in Sfx::ALL.iter().enumerate() {
            assert_eq!(*sfx as usize, i);
        }
    }

    #[test]
    fn zone_drone_loops_seamlessly() {
        let b = Sfx::ZoneDrone.synthesize();
        let jump = (b[0] - b[b.len() - 1]).abs();
        let typical = b.windows(2).map(|w| (w[0] - w[1]).abs()).fold(0.0f32, f32::max);
        assert!(jump <= typical * 1.5, "loop seam jump {jump} vs max step {typical}");
    }

    #[test]
    fn footsteps_are_short_soft_and_click_free() {
        let walk_a = Sfx::FootstepA.synthesize();
        let walk_b = Sfx::FootstepB.synthesize();
        let sprint_a = Sfx::FootstepSprintA.synthesize();
        let sprint_b = Sfx::FootstepSprintB.synthesize();

        assert!(walk_a.len() as f32 / SR <= 0.08);
        assert!(sprint_a.len() < walk_a.len(), "sprint footsteps should be shorter than walk");
        assert!(sprint_b.len() < walk_b.len(), "sprint footsteps should be shorter than walk");

        let (walk_peak, _) = peak_rms(&walk_a);
        let (sprint_peak, _) = peak_rms(&sprint_a);
        assert!(sprint_peak < walk_peak, "sprint peak {sprint_peak} should be softer than walk peak {walk_peak}");

        for (name, buf) in [("walk_a", &walk_a), ("walk_b", &walk_b), ("sprint_a", &sprint_a), ("sprint_b", &sprint_b)] {
            assert!(buf[0].abs() < 1e-3, "{name} start click {}", buf[0]);
            assert!(buf[buf.len() - 1].abs() < 1e-3, "{name} end click {}", buf[buf.len() - 1]);
            let mean = buf.iter().sum::<f32>() / buf.len() as f32;
            assert!(mean.abs() < 1e-3, "{name} dc offset {mean}");
        }
    }

    #[test]
    fn weapon_shot_mapping_covers_power_weapons() {
        assert_eq!(Sfx::shot(WeaponKind::HeavyShotgun), Sfx::ShotShotgun);
        assert_eq!(Sfx::shot(WeaponKind::RocketLauncher), Sfx::ShotShotgun);
        assert_eq!(Sfx::shot(WeaponKind::RailSniper), Sfx::ShotSniper);
    }
}
