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
    ZoneWhoosh,
    MatchHorn,
    DeathSting,
    VictorySting,
}

impl Sfx {
    pub const ALL: [Sfx; 21] = [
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
        Sfx::ZoneWhoosh,
        Sfx::MatchHorn,
        Sfx::DeathSting,
        Sfx::VictorySting,
    ];

    pub fn shot(weapon: WeaponKind) -> Sfx {
        match weapon {
            WeaponKind::Pistol => Sfx::ShotPistol,
            WeaponKind::Smg => Sfx::ShotSmg,
            WeaponKind::Rifle => Sfx::ShotRifle,
            WeaponKind::Shotgun => Sfx::ShotShotgun,
            WeaponKind::Sniper => Sfx::ShotSniper,
            WeaponKind::HeavyShotgun => Sfx::ShotShotgun,
            WeaponKind::RailSniper => Sfx::ShotSniper,
            WeaponKind::RocketLauncher => Sfx::ShotRifle,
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
            Sfx::Pickup => "pickup",
            Sfx::Reload => "reload",
            Sfx::Equip => "equip",
            Sfx::Medkit => "medkit",
            Sfx::Jump => "jump",
            Sfx::Land => "land",
            Sfx::ZoneDrone => "zone_drone",
            Sfx::ZoneWhoosh => "zone_whoosh",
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
                tone(&mut b, 0.0, 0.05, 900.0, &[1.0], 0.0005, 0.01, );
                soft_clip(&mut b, 1.5);
                normalize(b, 0.85)
            }
            Sfx::FootstepA | Sfx::FootstepB => {
                let pitch = if self == Sfx::FootstepA { 1.0 } else { 0.85 };
                let mut b = buf(0.18);
                add_noise(&mut b, r, 0.0, 0.18, 0.0, Some(420.0 * pitch), 0.03, 1.0);
                sweep(&mut b, 0.0, 0.15, 95.0 * pitch, 60.0 * pitch, 0.03, 0.002, 0.03, 0.5);
                add_noise(&mut b, r, 0.005, 0.05, 2500.0, None, 0.008, 0.12);
                normalize(b, 0.5)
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
                for (i, s) in b.iter_mut().enumerate() {
                    let t = i as f32 / SR;
                    let u = t / len;
                    let f = 400.0 * 2f32.powf(u) * (1.0 + 0.004 * (TAU * 6.0 * t).sin());
                    p1 += TAU * f / SR;
                    p2 += TAU * f * 1.5 / SR;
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
            Sfx::ZoneWhoosh => {
                let len = 1.7;
                let mut b = buf(len);
                let (mut lp, mut lp2, mut ph) = (0.0f32, 0.0f32, 0.0f32);
                for (i, s) in b.iter_mut().enumerate() {
                    let t = i as f32 / SR;
                    let u = t / len;
                    let cutoff = 200.0 + 2800.0 * (PI * u.powf(0.7)).sin().powi(2);
                    let a = one_pole(cutoff);
                    lp += a * (noise(r) - lp);
                    lp2 += a * (lp - lp2);
                    let env = (PI * u).sin().powf(1.2);
                    ph += TAU * (300.0 - 180.0 * u) / SR;
                    *s += env * (lp2 * 3.0 + 0.2 * ph.sin());
                }
                normalize(b, 0.7)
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

/// Attack (linear) / exponential decay envelope.
fn env(t: f32, attack: f32, tau: f32) -> f32 {
    let a = if attack > 0.0 { (t / attack).min(1.0) } else { 1.0 };
    a * (-t / tau).exp()
}

/// Adds a noise burst filtered by an optional highpass and/or lowpass (one-pole, two stages).
fn add_noise(b: &mut [f32], r: &mut SplitMix64, start: f32, dur: f32, hp: f32, lp: Option<f32>, tau: f32, gain: f32) {
    let (hp_a, lp_a) = (one_pole(hp.max(1.0)), lp.map(one_pole));
    let (mut h1, mut h2, mut l1, mut l2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let s0 = idx(start);
    for i in 0..idx(dur) {
        let Some(out) = b.get_mut(s0 + i) else { break };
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
        *out += x * gain * env(i as f32 / SR, 0.0005, tau);
    }
}

/// Adds an additive tone with harmonic amplitudes `harm[k]` for harmonic k+1.
fn tone(b: &mut [f32], start: f32, dur: f32, freq: f32, harm: &[f32], attack: f32, tau: f32) {
    let s0 = idx(start);
    let n = idx(dur);
    for i in 0..n {
        let Some(out) = b.get_mut(s0 + i) else { break };
        let t = i as f32 / SR;
        // Short release at the end to avoid clicks.
        let rel = ((n - i) as f32 / (0.01 * SR)).min(1.0);
        let mut v = 0.0;
        for (k, &h) in harm.iter().enumerate() {
            if h != 0.0 {
                v += h * (TAU * freq * (k + 1) as f32 * t).sin();
            }
        }
        *out += v * env(t, attack, tau) * rel;
    }
}

/// Adds a sine whose frequency glides exponentially from `f0` to `f1` with time constant `glide`.
#[allow(clippy::too_many_arguments)]
fn sweep(b: &mut [f32], start: f32, dur: f32, f0: f32, f1: f32, glide: f32, attack: f32, tau: f32, gain: f32) {
    let s0 = idx(start);
    let mut ph = 0.0f32;
    for i in 0..idx(dur) {
        let Some(out) = b.get_mut(s0 + i) else { break };
        let t = i as f32 / SR;
        let f = f1 + (f0 - f1) * (-t / glide).exp();
        ph += TAU * f / SR;
        *out += gain * ph.sin() * env(t, attack, tau);
    }
}

/// Brass-like horn: band-limited sawtooth with slow attack, vibrato and release.
fn horn(b: &mut [f32], start: f32, dur: f32, freq: f32, gain: f32) {
    let s0 = idx(start);
    let mut ph = 0.0f32;
    for i in 0..idx(dur) {
        let Some(out) = b.get_mut(s0 + i) else { break };
        let t = i as f32 / SR;
        let f = freq * (1.0 + 0.006 * (TAU * 5.0 * t).sin() * (t / 0.4).min(1.0));
        ph += TAU * f / SR;
        let mut v = 0.0;
        for k in 1..=10 {
            v += (ph * k as f32).sin() / k as f32 * (1.0 - k as f32 / 12.0);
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
        let dry = b.clone();
        let a = one_pole(1200.0);
        for &(delay, gain) in g.echoes {
            let d = idx(delay);
            let mut lp = 0.0f32;
            for i in d..b.len() {
                lp += a * (dry[i - d] - lp);
                b[i] += lp * gain;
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

/// Seamless 6 s storm loop: low rumbling noise with a slow LFO and beating sub tones.
fn zone_drone(r: &mut SplitMix64) -> Vec<f32> {
    let len = 6.0;
    let n = idx(len);
    let fade = idx(0.5);
    let (a1, a2) = (one_pole(140.0), one_pole(380.0));
    let (mut l1, mut l2, mut m1, mut m2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    // Two filtered noise beds, generated past the end for the crossfade.
    let mut low = Vec::with_capacity(n + fade);
    let mut mid = Vec::with_capacity(n + fade);
    for _ in 0..n + fade {
        let x = noise(r);
        l1 += a1 * (x - l1);
        l2 += a1 * (l1 - l2);
        m1 += a2 * (x - m1);
        m2 += a2 * (m1 - m2);
        low.push(l2);
        mid.push(m2 - l2);
    }
    let mut b = vec![0.0f32; n];
    for (i, s) in b.iter_mut().enumerate() {
        let (lo, mi) = if i < fade {
            let w = i as f32 / fade as f32;
            (low[i] * w + low[n + i] * (1.0 - w), mid[i] * w + mid[n + i] * (1.0 - w))
        } else {
            (low[i], mid[i])
        };
        let t = i as f32 / SR;
        // LFO periods divide 6 s exactly so the loop is seamless.
        let lfo = 0.65 + 0.35 * (TAU * t / 2.0).sin();
        let gust = 0.5 + 0.5 * (TAU * t / 3.0 + 1.0).sin();
        let sub = (TAU * 55.0 * t).sin() + (TAU * 55.5 * t).sin() * 0.8 + (TAU * 82.5 * t).sin() * 0.3;
        *s = lo * 5.0 * lfo + mi * 2.5 * gust + sub * 0.12;
    }
    normalize(b, 0.6)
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
            println!("{:<14} {:>5.2}s peak {:.3} ({:>6.1} dBFS) rms {:.3} ({:>6.1} dBFS)", sfx.name(), b.len() as f32 / SR, peak, 20.0 * peak.log10(), rms, 20.0 * rms.log10());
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
}
