//! Ducking: step the non-voice mix back while the mic hears speech.
//!
//! The engine already knows the mic's level, so this is a gain envelope on the
//! sound bus only. The voice is summed in after it, which is why talking never
//! gets quieter — only the music and effects underneath do.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Config {
    pub enabled: bool,
    /// How far to drop, in dB (negative). -12 is a polite step back.
    pub amount_db: f32,
    /// Mic RMS above this opens the duck, in dBFS.
    pub threshold_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: false,
            amount_db: -12.0,
            threshold_db: -35.0,
            attack_ms: 20.0,
            release_ms: 300.0,
        }
    }
}

pub struct Ducker {
    gain: f32,
}

impl Default for Ducker {
    fn default() -> Self {
        Self::new()
    }
}

impl Ducker {
    pub fn new() -> Self {
        Self { gain: 1.0 }
    }

    /// Apply the envelope to one interleaved block. `level_db` is the mic's RMS
    /// for the same block; the gain moves per sample so there is no zipper.
    pub fn process(&mut self, buf: &mut [f32], level_db: f32, cfg: Config, rate: u32) {
        let target = if cfg.enabled && level_db > cfg.threshold_db {
            10f32.powf(cfg.amount_db.clamp(-40.0, 0.0) / 20.0)
        } else {
            1.0
        };
        let ms = if target < self.gain {
            cfg.attack_ms
        } else {
            cfg.release_ms
        };
        let coeff = 1.0 - (-1.0 / (ms.max(1.0) * rate as f32 / 1000.0)).exp();
        for s in buf.iter_mut() {
            self.gain += (target - self.gain) * coeff;
            *s *= self.gain;
        }
    }

    pub fn gain(&self) -> f32 {
        self.gain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> Config {
        Config {
            enabled: true,
            amount_db: -12.0,
            threshold_db: -35.0,
            attack_ms: 5.0,
            release_ms: 50.0,
        }
    }

    #[test]
    fn speech_pulls_the_mix_down_and_silence_lets_it_back() {
        let mut d = Ducker::new();
        let mut loud = vec![1.0f32; 4800];
        d.process(&mut loud, -20.0, cfg(), 48_000);
        assert!(loud[4799] < 0.5, "gain did not duck: {}", loud[4799]);

        let mut quiet = vec![1.0f32; 48_000];
        d.process(&mut quiet, -60.0, cfg(), 48_000);
        assert!(quiet[47_999] > 0.9, "gain did not recover: {}", quiet[47_999]);
    }

    #[test]
    fn disabled_is_transparent() {
        let mut d = Ducker::new();
        let mut buf = vec![1.0f32; 480];
        let mut c = cfg();
        c.enabled = false;
        d.process(&mut buf, 0.0, c, 48_000);
        assert!(buf.iter().all(|s| (*s - 1.0).abs() < 1e-6));
    }
}
