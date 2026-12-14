//! Cross-platform input via `cpal` (the microphone / any capture device).

use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use super::AudioInput;
use crate::{
    device_format::{channel, select},
    resample::StreamResampler,
};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

const RING_FRAMES: usize = 48_000; // ~1s slack; drained promptly by `read`

pub struct CpalInput {
    failed: Arc<AtomicBool>,
    convert: Option<StreamResampler>,
    samples: Vec<f32>,
    target: String,
    rate: u32,
    channels: u16,
    consumer: Option<rtrb::Consumer<f32>>,
    quit: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl CpalInput {
    pub fn new(target: impl Into<String>, rate: u32, channels: u16) -> Self {
        Self {
            failed: Arc::default(),
            convert: None,
            samples: Vec::new(),
            target: target.into(),
            rate,
            channels,
            consumer: None,
            quit: None,
            thread: None,
        }
    }

    pub fn target(&self) -> &str {
        &self.target
    }
}

fn find_input_device(host: &cpal::Host, target: &str) -> Option<cpal::Device> {
    if target.is_empty() {
        return host.default_input_device();
    }
    host.input_devices().ok()?.find(|d| d.to_string() == target)
}

fn build_stream(
    target: &str,
    channels: u16,
    rate: u32,
    producer: rtrb::Producer<f32>,
    failed: Arc<AtomicBool>,
) -> Result<(cpal::Stream, u32)> {
    let host = cpal::default_host();
    let device = find_input_device(&host, target)
        .ok_or_else(|| anyhow!("input device not found: {target:?}"))?;
    let choice = select(device.supported_input_configs()?, rate, channels)?;
    let hz = choice.sample_rate();
    let config = choice.config();
    use cpal::SampleFormat as F;
    macro_rules! open {
        ($t:ty) => {
            native::<$t>(&device, config, channels as usize, producer, failed)?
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

fn native<T: cpal::SizedSample>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    bus: usize,
    mut producer: rtrb::Producer<f32>,
    failed: Arc<AtomicBool>,
) -> Result<cpal::Stream>
where
    f32: cpal::FromSample<T>,
{
    use cpal::Sample;
    let width = config.channels as usize;
    let mut frame = vec![0.0; width];
    let stream = device.build_input_stream(
        config,
        move |data: &[T], _| {
            for chunk in data.chunks_exact(width) {
                if producer.slots() < bus {
                    break;
                }
                for (dst, src) in frame.iter_mut().zip(chunk) {
                    *dst = f32::from_sample(*src);
                }
                if producer
                    .write_chunk_uninit(bus)
                    .map(|chunk| chunk.fill_from_iter((0..bus).map(|i| channel(&frame, bus, i))))
                    .is_err()
                {
                    break;
                }
            }
        },
        move |e| {
            failed.store(true, Ordering::Release);
            log::warn!("[cpal-input] {e}");
        },
        None,
    )?;
    Ok(stream)
}

impl AudioInput for CpalInput {
    fn start(&mut self) -> Result<()> {
        if self.consumer.is_some() {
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
        let handle =
            thread::Builder::new()
                .name("cpal-in".into())
                .spawn(
                    move || match build_stream(&target, channels, rate, producer, failed) {
                        Ok((stream, hz)) => {
                            let _ = ready_tx.send(Ok(hz));
                            let _ = rx.recv();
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
        self.convert = (hz != rate).then(|| StreamResampler::new(hz, rate, channels));
        self.samples.clear();
        self.consumer = Some(consumer);
        self.quit = Some(tx);
        self.thread = Some(handle);
        Ok(())
    }

    fn read(&mut self, out: &mut [f32]) -> Result<usize> {
        let consumer = self
            .consumer
            .as_mut()
            .ok_or_else(|| anyhow!("input not started"))?;
        anyhow::ensure!(
            !self.failed.load(Ordering::Acquire) && !consumer.is_abandoned(),
            "Microphone disconnected"
        );
        let ch = self.channels as usize;
        let len = consumer.slots().min(out.len()) / ch * ch;
        if let Some(convert) = self.convert.as_mut() {
            if self.samples.len() < out.len() && len > 0 {
                consumer.pop_entire_slice(&mut out[..len]).unwrap();
                convert.process(&out[..len], &mut self.samples);
            }
            let n = self.samples.len().min(out.len()) / ch * ch;
            out[..n].copy_from_slice(&self.samples[..n]);
            self.samples.drain(..n);
            Ok(n)
        } else {
            consumer.pop_entire_slice(&mut out[..len]).unwrap();
            Ok(len)
        }
    }

    fn stop(&mut self) {
        self.consumer = None;
        if let Some(q) = self.quit.take() {
            let _ = q.send(());
        }
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }
}

impl Drop for CpalInput {
    fn drop(&mut self) {
        self.stop();
    }
}
