//! 16-bit PCM WAV encoding plus the in-memory [`SfxClip`] asset that plays such buffers.
//!
//! Bevy's default feature set only decodes Ogg Vorbis (`wav` is an opt-in feature), so a WAV
//! `AudioSource` would fail to decode at runtime. Instead the synthesized WAV bytes are wrapped in
//! our own [`Decodable`] asset that reads the PCM directly and applies a constant stereo pan.

use std::sync::Arc;
use std::time::Duration;

use bevy::audio::{ChannelCount, Decodable, Sample, SampleRate, Source};
use bevy::prelude::*;

pub const SAMPLE_RATE: u32 = 44_100;
pub const HEADER_LEN: usize = 44;

/// Encodes mono `f32` samples (nominally in [-1, 1]; clamped) as a 16-bit PCM mono WAV file.
pub fn encode_wav(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(HEADER_LEN + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        let s = if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 };
        out.extend_from_slice(&((s * i16::MAX as f32).round() as i16).to_le_bytes());
    }
    out
}

/// Number of PCM samples in a WAV produced by [`encode_wav`].
pub fn sample_count(wav: &[u8]) -> usize {
    wav.len().saturating_sub(HEADER_LEN) / 2
}

fn sample_at(wav: &[u8], i: usize) -> f32 {
    let o = HEADER_LEN + i * 2;
    i16::from_le_bytes([wav[o], wav[o + 1]]) as f32 / i16::MAX as f32
}

/// Synthesized sound: a mono 16-bit WAV buffer played back as stereo with a fixed pan.
/// Several clips may share the same `wav` bytes with different pans.
#[derive(Asset, TypePath, Clone)]
pub struct SfxClip {
    pub wav: Arc<[u8]>,
    /// -1 = hard left, 0 = center, +1 = hard right.
    pub pan: f32,
}

pub struct SfxDecoder {
    wav: Arc<[u8]>,
    len: usize,
    pos: usize,
    gains: [f32; 2],
    channel: usize,
    current: f32,
}

impl Iterator for SfxDecoder {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        if self.channel == 0 {
            if self.pos >= self.len {
                return None;
            }
            self.current = sample_at(&self.wav, self.pos);
            self.pos += 1;
        }
        let out = self.current * self.gains[self.channel];
        self.channel ^= 1;
        Some(out as Sample)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = (self.len - self.pos) * 2 + self.channel;
        (n, Some(n))
    }
}

impl Source for SfxDecoder {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).unwrap()
    }

    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(SAMPLE_RATE).unwrap()
    }

    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f64(self.len as f64 / SAMPLE_RATE as f64))
    }
}

/// Balance-style pan: center is unity on both sides, the far side fades to 0 at |pan| = 1.
pub fn pan_gains(pan: f32) -> [f32; 2] {
    let p = pan.clamp(-1.0, 1.0);
    [(1.0 - p).min(1.0), (1.0 + p).min(1.0)]
}

impl Decodable for SfxClip {
    type Decoder = SfxDecoder;

    fn decoder(&self) -> SfxDecoder {
        SfxDecoder { wav: self.wav.clone(), len: sample_count(&self.wav), pos: 0, gains: pan_gains(self.pan), channel: 0, current: 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn riff_header_is_valid() {
        let samples = vec![0.25f32; 1000];
        let wav = encode_wav(&samples, SAMPLE_RATE);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(wav[4..8].try_into().unwrap()) as usize, wav.len() - 8);
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(u32::from_le_bytes(wav[16..20].try_into().unwrap()), 16);
        assert_eq!(u16::from_le_bytes(wav[20..22].try_into().unwrap()), 1, "PCM");
        assert_eq!(u16::from_le_bytes(wav[22..24].try_into().unwrap()), 1, "mono");
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), SAMPLE_RATE);
        assert_eq!(u32::from_le_bytes(wav[28..32].try_into().unwrap()), SAMPLE_RATE * 2);
        assert_eq!(u16::from_le_bytes(wav[32..34].try_into().unwrap()), 2);
        assert_eq!(u16::from_le_bytes(wav[34..36].try_into().unwrap()), 16);
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(u32::from_le_bytes(wav[40..44].try_into().unwrap()), 2000);
    }

    #[test]
    fn sample_count_matches() {
        for n in [0usize, 1, 441, 44_100] {
            let wav = encode_wav(&vec![0.0; n], SAMPLE_RATE);
            assert_eq!(wav.len(), HEADER_LEN + n * 2);
            assert_eq!(sample_count(&wav), n);
        }
    }

    #[test]
    fn out_of_range_samples_clamp_without_wrapping() {
        let wav = encode_wav(&[2.0, -2.0, 1.0, -1.0, f32::NAN, f32::INFINITY, 0.5], SAMPLE_RATE);
        let pcm: Vec<i16> = wav[HEADER_LEN..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
        assert_eq!(pcm, vec![i16::MAX, -i16::MAX, i16::MAX, -i16::MAX, 0, 0, 16384]);
    }

    #[test]
    fn decoder_round_trips_and_pans() {
        let samples = [0.5f32, -0.5, 0.25];
        let clip = SfxClip { wav: encode_wav(&samples, SAMPLE_RATE).into(), pan: 0.0 };
        let out: Vec<f32> = clip.decoder().collect();
        assert_eq!(out.len(), 6);
        for (i, s) in samples.iter().enumerate() {
            assert!((out[i * 2] - s).abs() < 1e-3 && (out[i * 2 + 1] - s).abs() < 1e-3);
        }
        let right = SfxClip { pan: 1.0, ..clip };
        let out: Vec<f32> = right.decoder().collect();
        assert_eq!(out[0], 0.0);
        assert!((out[1] - 0.5).abs() < 1e-3);
    }
}
