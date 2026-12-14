//! Cross-platform output via `cpal` (WASAPI on Windows, CoreAudio on macOS).
//!
//! Mirrors the PipeWire backend: the engine writer pushes interleaved f32 into
//! a ring; a cpal output stream (built on its own thread, so we don't rely on
//! `cpal::Stream: Send`) drains it. The device is chosen **by name** (e.g.
//! `CABLE Input` on Windows, `BlackHole 2ch` on macOS).

use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use super::AudioOutput;
use crate::{
    device_format::{channel, select},
    resample::StreamResampler,
};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

/// Ring slack. Small = low latency; too small underruns.
const RING_FRAMES: usize = 4096;

pub struct CpalOutput {
    failed: Arc<AtomicBool>,
    convert: Option<StreamResampler>,
    samples: Vec<f32>,
    target: String,
    rate: u32,
    channels: u16,
    producer: Option<rtrb::Producer<f32>>,
    quit: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl CpalOutput {
    pub fn new(target: impl Into<String>, rate: u32, channels: u16) -> Self {
        Self {
            failed: Arc::default(),
            convert: None,
            samples: Vec::new(),
            target: target.into(),
            rate,
            channels,
            producer: None,
            quit: None,
            thread: None,
        }
    }

    pub fn target(&self) -> &str {
        &self.target
    }
}

fn find_output_device(host: &cpal::Host, target: &str) -> Option<cpal::Device> {
    if target.is_empty() {
        return host.default_output_device();
    }
    host.output_devices()
        .ok()?
        .find(|d| d.to_string() == target)
}

fn build_stream(
    target: &str,
    channels: u16,
    rate: u32,
    consumer: rtrb::Consumer<f32>,
    failed: Arc<AtomicBool>,
) -> Result<(cpal::Stream, u32)> {
    let host = cpal::default_host();
    let device = find_output_device(&host, target)
        .ok_or_else(|| anyhow!("output device not found: {target:?}"))?;
    let choice = select(device.supported_output_configs()?, rate, channels)?;
    let hz = choice.sample_rate();
    let config = choice.config();
    use cpal::SampleFormat as F;
    macro_rules! open {
        ($t:ty) => {
            native::<$t>(&device, config, channels as usize, consumer, failed)?
        };
    }
    let stream = match choice.sample_format() {
        F::F32 => open!(f32),
        F::I16 => open!(i16),
        F::I32 => open!(i32),
        F::U16 => open!(u16),
        _ => anyhow::bail!("Unsupported PCM format"),
    };
    stream.play()?;
    Ok((stream, hz))
}

fn native<T: cpal::SizedSample + cpal::FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    bus: usize,
    mut consumer: rtrb::Consumer<f32>,
    failed: Arc<AtomicBool>,
) -> Result<cpal::Stream> {
    let width = config.channels as usize;
    let mut frame = vec![0.0; bus];
    let stream = device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            for chunk in data.chunks_exact_mut(width) {
                if consumer.pop_entire_slice(&mut frame).is_err() {
                    frame.fill(0.0);
                }
                for (i, s) in chunk.iter_mut().enumerate() {
                    *s = T::from_sample(channel(&frame, width, i).clamp(-1., 1.));
                }
            }
        },
        move |e| {
            failed.store(true, Ordering::Release);
            log::warn!("[cpal-output] {e}");
        },
        None,
    )?;
    Ok(stream)
}

impl AudioOutput for CpalOutput {
    fn start(&mut self) -> Result<()> {
        if self.producer.is_some() {
            return Ok(());
        }
        let cap = RING_FRAMES * self.channels as usize;
        let (producer, consumer) = rtrb::RingBuffer::<f32>::new(cap);
        let (tx, rx) = mpsc::channel::<()>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<u32, String>>();

        self.failed = Arc::default();
        let failed = self.failed.clone();
        let target = self.target.clone();
        let rate = self.rate;
        let channels = self.channels;
        let handle = thread::Builder::new()
            .name("cpal-out".into())
            .spawn(
                move || match build_stream(&target, channels, rate, consumer, failed) {
                    Ok((stream, hz)) => {
                        let _ = ready_tx.send(Ok(hz));
                        let _ = rx.recv(); // keep the stream alive until asked to stop
                        drop(stream);
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e.to_string()));
                    }
                },
            )?;

        let hz = ready_rx
            .recv_timeout(Duration::from_secs(3))
            .map_err(|e| anyhow!("Audio device startup failed: {e}"))?
            .map_err(|e| anyhow!(e))?;
        self.convert = (hz != rate).then(|| StreamResampler::new(rate, hz, channels));
        self.samples.clear();
        self.producer = Some(producer);
        self.quit = Some(tx);
        self.thread = Some(handle);
        Ok(())
    }

    fn push(&mut self, interleaved: &[f32]) -> Result<()> {
        let producer = self
            .producer
            .as_mut()
            .ok_or_else(|| anyhow!("output not started"))?;
        anyhow::ensure!(!self.failed.load(Ordering::Acquire), "Output disconnected");
        let mut rest = if let Some(convert) = self.convert.as_mut() {
            self.samples.clear();
            convert.process(interleaved, &mut self.samples);
            self.samples.as_slice()
        } else {
            interleaved
        };
        let started = std::time::Instant::now();
        while !rest.is_empty() {
            anyhow::ensure!(
                !producer.is_abandoned() && started.elapsed() < Duration::from_secs(1),
                "Audio device stopped consuming samples"
            );
            let free = producer.slots();
            if free == 0 {
                thread::sleep(Duration::from_millis(1));
                continue;
            }
            let n = free.min(rest.len());
            match producer.push_entire_slice(&rest[..n]) {
                Ok(()) => rest = &rest[n..],
                Err(_) => thread::sleep(Duration::from_millis(1)),
            }
        }
        Ok(())
    }

    fn stop(&mut self) {
        self.producer = None;
        if let Some(q) = self.quit.take() {
            let _ = q.send(());
        }
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }

    fn latency_hint_ms(&self) -> u32 {
        (RING_FRAMES as u32 * 1000) / self.rate.max(1)
    }
}

impl Drop for CpalOutput {
    fn drop(&mut self) {
        self.stop();
    }
}
