//! Non-destructive clip envelopes shared by stream voices and offline export.
use crate::{bus::BusFormat, decode::StreamDecoder, timeline::Clip};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Edit {
    pub offset: f64,
    pub length: Option<f64>,
    pub fade_in: f64,
    pub fade_out: f64,
}

impl Edit {
    pub fn duration(self, source: impl FnOnce() -> f64) -> f64 {
        self.length
            .unwrap_or_else(|| source() - self.offset)
            .max(0.0)
    }
}

pub(crate) struct Window {
    channels: usize,
    discard: usize,
    cursor: usize,
    end: usize,
    attack: usize,
    release: usize,
}

impl Window {
    pub fn new(edit: Edit, fmt: BusFormat, skip: f64, discard: f64) -> Self {
        let frames = |seconds: f64| (seconds * fmt.rate as f64).round() as usize;
        Self {
            channels: fmt.channels as usize,
            discard: frames(discard),
            cursor: frames(skip),
            end: edit.length.map(frames).unwrap_or(usize::MAX),
            attack: frames(edit.fade_in),
            release: frames(edit.fade_out),
        }
    }

    pub fn finished(&self) -> bool {
        self.cursor >= self.end
    }

    pub fn apply(&mut self, out: &mut Vec<f32>, start: usize) {
        let frames = (out.len() - start) / self.channels;
        let drop = self.discard.min(frames);
        self.discard -= drop;
        let count = (frames - drop).min(self.end - self.cursor);
        if drop > 0 {
            out.copy_within(start + drop * self.channels.., start);
        }
        out.truncate(start + count * self.channels);
        for frame in out[start..].chunks_exact_mut(self.channels) {
            let remaining = self.end - self.cursor - 1;
            if self.cursor < self.attack || remaining < self.release {
                let gain = (self.cursor as f32 / self.attack.max(1) as f32)
                    .min(remaining as f32 / self.release.max(1) as f32)
                    .min(1.0);
                for sample in frame {
                    *sample *= gain;
                }
            }
            self.cursor += 1;
        }
    }
}

struct Source {
    decoder: StreamDecoder,
    gain: f32,
    chunk: Vec<f32>,
    pos: usize,
}

impl Source {
    fn mix(&mut self, dst: &mut [f32]) -> Result<bool> {
        for sample in dst {
            if self.pos == self.chunk.len() {
                self.chunk.clear();
                self.pos = 0;
                if self.decoder.next_chunk(&mut self.chunk)? == 0 {
                    return Ok(false);
                }
            }
            *sample += self.chunk[self.pos] * self.gain;
            self.pos += 1;
        }
        Ok(true)
    }
}

/// Mix only active sources, one block at a time. Never truncate the destination
/// before a complete WAV is ready, and reject overwriting an input.
pub fn export(mut clips: Vec<Clip>, path: &Path) -> Result<()> {
    let fmt = BusFormat::default();
    let spec = hound::WavSpec {
        channels: fmt.channels,
        sample_rate: fmt.rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let frames = |seconds: f64| (seconds * fmt.rate as f64).round() as usize;
    let mut total = 0;
    let destination = path.canonicalize().ok();
    for clip in &clips {
        if let Some(dest) = &destination {
            ensure!(
                Path::new(&clip.path).canonicalize().ok().as_ref() != Some(dest),
                "Choose a different file, not a source clip"
            );
        }
        let length = clip.edit.length.context("Missing clip length")?;
        ensure!(
            clip.start >= 0.0 && length > 0.0 && clip.start + length < 22000.0,
            "Invalid clip or WAV too long"
        );
        total = total.max(frames(clip.start) + frames(length));
    }
    clips.retain(|c| c.gain > 0.0);
    ensure!(!clips.is_empty(), "No audible clips to export");
    clips.sort_by(|a, b| b.start.total_cmp(&a.start));
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().context("Invalid destination")?)?;
    let mut writer = hound::WavWriter::new(std::io::BufWriter::new(temp.as_file_mut()), spec)?;
    let mut active: Vec<Source> = Vec::new();
    let channels = fmt.channels as usize;
    let mut block = vec![0.0; 4096 * channels];
    for start in (0..total).step_by(4096) {
        let end = (start + 4096).min(total);
        let dst = &mut block[..(end - start) * channels];
        dst.fill(0.0);
        let mut i = 0;
        while i < active.len() {
            if active[i].mix(dst)? {
                i += 1;
            } else {
                active.swap_remove(i);
            }
        }
        while clips.last().is_some_and(|c| frames(c.start) < end) {
            let c = clips.pop().unwrap();
            let mut decoder = StreamDecoder::open(Path::new(&c.path), fmt)
                .with_context(|| format!("Cannot decode {}", c.path))?;
            decoder.set_edit(c.edit, 0.0)?;
            let mut src = Source {
                decoder,
                gain: c.gain,
                chunk: Vec::new(),
                pos: 0,
            };
            if src.mix(&mut dst[(frames(c.start) - start) * channels..])? {
                active.push(src);
            }
        }
        for &s in dst.iter() {
            writer.write_sample((s.clamp(-1.0, 1.0) * 32767.0).round() as i16)?;
        }
    }
    writer.finalize()?;
    temp.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_trims_mixes_and_fades_real_pcm() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("input.wav");
        let output = dir.path().join("output.wav");
        let mut w = hound::WavWriter::create(
            &input,
            hound::WavSpec {
                channels: 2,
                sample_rate: 48000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )?;
        for i in 0..24000 {
            let sample = if i < 4800 { -16000i16 } else { 16000i16 };
            w.write_sample(sample)?;
            w.write_sample(sample)?;
        }
        w.finalize()?;
        let clip = Clip {
            id: "a".into(),
            path: input.to_string_lossy().into_owned(),
            track: 0,
            start: 0.01,
            gain: 0.25,
            edit: Edit {
                offset: 0.1,
                length: Some(0.2),
                fade_in: 0.01,
                fade_out: 0.01,
            },
        };
        assert!(export(vec![clip.clone()], &input).is_err());
        // Resume halfway into the attack through the real stream ring.
        let mut voice = crate::stream::segment(
            input.clone(), BusFormat::default(), false, 0.005, Some(clip.edit),
        )?;
        let mut audio = vec![0.0; 24000];
        let mut size = 0;
        for _ in 0..1000 {
            let n = voice.read(&mut audio[size..]);
            size += n;
            if n == 0 && voice.eof() { break; }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(size, 9360 * 2);
        assert!((audio[0] - 8000.0 / 32768.0).abs() < 0.001);
        assert_eq!(audio[size - 1], 0.0);
        let mut muted = clip.clone();
        muted.gain = 0.0;
        export(vec![clip.clone(), clip, muted], &output)?;
        let samples = hound::WavReader::open(output)?
            .into_samples::<i16>()
            .collect::<Result<Vec<_>, _>>()?;
        assert_eq!(samples.len(), 10080 * 2);
        assert!(samples[..962].iter().all(|s| *s == 0));
        assert!((samples[720 * 2] - 4000).abs() < 4);
        assert!((samples[5100 * 2] - 8000).abs() < 4);
        assert_eq!(samples.last(), Some(&0));
        Ok(())
    }
}
