//! Negotiate a native CPAL format; PipeWire negotiates the bus format itself.
use anyhow::Result;
use cpal::{SampleFormat as F, SupportedStreamConfig, SupportedStreamConfigRange};

pub fn select(
    ranges: impl Iterator<Item = SupportedStreamConfigRange>,
    rate: u32,
    channels: u16,
) -> Result<SupportedStreamConfig> {
    ranges
        .filter_map(|r| {
            let rank = match r.sample_format() {
                F::F32 => 0,
                F::I16 => 1,
                F::I32 => 2,
                F::U16 => 3,
                _ => return None,
            };
            let ch = r.channels();
            if ch == 0 || ch > 32 {
                return None;
            }
            let hz = rate.clamp(r.min_sample_rate(), r.max_sample_rate());
            if !(8000..=384000).contains(&hz) {
                return None;
            }
            let score = (
                ch < channels,
                rate.abs_diff(hz),
                channels.abs_diff(ch),
                rank,
            );
            Some((score, r.with_sample_rate(hz)))
        })
        .min_by_key(|p| p.0)
        .map(|p| p.1)
        .ok_or_else(|| {
            anyhow::anyhow!("No compatible audio format. Try 48 kHz float or 16-bit PCM.")
        })
}

// Map an interleaved device frame to the bus, or vice versa. Never send
// stereo programme material to the surround or subwoofer channels.
pub fn channel(src: &[f32], dst_len: usize, i: usize) -> f32 {
    if dst_len == 1 && src.len() >= 2 {
        (src[0] + src[1]) * 0.5
    } else if src.len() == 1 && i < 2 {
        src[0]
    } else {
        src.get(i).copied().unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fallback_to_mono_integer_and_prefer_native_when_available() {
        let range = |ch, rate, f| {
            SupportedStreamConfigRange::new(ch, rate, rate, cpal::SupportedBufferSize::Unknown, f)
        };
        let mono = range(1, 44100, F::I16);
        let c = select([mono.clone()].into_iter(), 48000, 2).unwrap();
        assert_eq!((c.channels(), c.sample_rate()), (1, 44100));
        let c = select([mono, range(2, 48000, F::F32)].into_iter(), 48000, 2).unwrap();
        assert_eq!(c.sample_format(), F::F32);
        assert_eq!(channel(&[0.8], 2, 1), 0.8);
        assert_eq!(channel(&[0.8, -0.4], 1, 0), 0.2);
        assert_eq!(channel(&[0.8, -0.4], 6, 3), 0.);
        assert!(select(std::iter::empty(), 48000, 2).is_err());
    }
}
