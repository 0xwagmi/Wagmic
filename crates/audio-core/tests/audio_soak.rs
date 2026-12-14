//! Run separately so Linux resource counts belong to this test alone.
use anyhow::Result;
use audio_core::{
    bus::sine, engine::Engine, input::AudioInput, mixer::Route, output::AudioOutput, BusFormat,
};
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering::Relaxed},
        Arc,
    },
    thread::sleep,
    time::{Duration, Instant},
};

#[derive(Default)]
struct Stats {
    blocks: AtomicUsize,
    signal: AtomicUsize,
    invalid: AtomicUsize,
    longest_ms: AtomicUsize,
}

struct Sink(Arc<Stats>, Instant);
impl AudioOutput for Sink {
    fn start(&mut self) -> Result<()> {
        Ok(())
    }
    fn stop(&mut self) {}
    fn latency_hint_ms(&self) -> u32 {
        0
    }
    fn push(&mut self, buf: &[f32]) -> Result<()> {
        self.0
            .longest_ms
            .fetch_max(self.1.elapsed().as_millis() as usize, Relaxed);
        self.1 = Instant::now();
        self.0.blocks.fetch_add(1, Relaxed);
        if buf.iter().any(|x| !x.is_finite() || x.abs() > 1.) {
            self.0.invalid.fetch_add(1, Relaxed);
        }
        if buf.iter().any(|x| x.abs() > 0.01) {
            self.0.signal.fetch_add(1, Relaxed);
        }
        Ok(())
    }
}
struct Mic(Instant);
impl AudioInput for Mic {
    fn start(&mut self) -> Result<()> {
        Ok(())
    }
    fn stop(&mut self) {}
    fn read(&mut self, buf: &mut [f32]) -> Result<usize> {
        if self.0.elapsed() < Duration::from_millis(10) {
            return Ok(0);
        }
        self.0 = Instant::now();
        buf.fill(0.1);
        Ok(buf.len())
    }
}

fn resources() -> (usize, usize, usize) {
    let count = |path| std::fs::read_dir(path).map_or(0, |d| d.count());
    let rss = std::fs::read_to_string("/proc/self/status")
        .unwrap_or_default()
        .lines()
        .find(|line| line.starts_with("VmRSS:"))
        .and_then(|line| line.split_whitespace().nth(1)?.parse().ok())
        .unwrap_or(0);
    (count("/proc/self/task"), count("/proc/self/fd"), rss)
}

#[test]
#[ignore = "real-time endurance run; set WAGMIFY_SOAK_SECS for duration"]
fn audio_soak() -> Result<()> {
    let seconds = std::env::var("WAGMIFY_SOAK_SECS")
        .unwrap_or_else(|_| "120".into())
        .parse::<u64>()?
        .max(5);
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("tone.wav");
    let fmt = BusFormat::default();
    let pcm = Arc::new(sine(fmt, 440., 1000, 0.35));
    let mut wav = hound::WavWriter::create(
        &file,
        hound::WavSpec {
            channels: fmt.channels,
            sample_rate: fmt.rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )?;
    for x in pcm.iter() {
        wav.write_sample((x * 32767.) as i16)?;
    }
    wav.finalize()?;
    let baseline = resources();
    let call = Arc::new(Stats::default());
    let monitor = Arc::new(Stats::default());
    let engine = Engine::new(fmt, Box::new(Sink(call.clone(), Instant::now())));

    let start = Instant::now();
    let mut cycles = 0;
    let mut worst_stop = Duration::ZERO;
    while start.elapsed() < Duration::from_secs(seconds) {
        let cycle = Instant::now();
        cycles += 1;
        engine.set_monitor(Some(Box::new(Sink(monitor.clone(), Instant::now()))))?;
        engine.set_input(Some(Box::new(Mic(Instant::now()))))?;
        assert!(engine.set_sidetone(true));
        engine.set_denoise(cycles % 2 == 0);

        for i in 0..96 {
            engine.play(i.to_string(), "effect", pcm.clone(), 0.1, true, Route::Both)?;
        }
        assert_eq!(engine.active().len(), 64);
        sleep(Duration::from_millis(300));
        engine.stop_all();
        for i in 0..4 {
            let id =
                engine.play_stream(i.to_string(), "music", file.clone(), 0.5, true, Route::Both)?;
            engine.set_paused(id, true);
            engine.seek(id, 0.4);
            engine.set_paused(id, false);
        }
        engine.play_timeline(
            vec![audio_core::timeline::Clip {
                id: "clip".into(),
                path: file.to_string_lossy().into_owned(),
                track: 0,
                start: 0.,
                gain: 0.3,
                edit: audio_core::arrangement::Edit {
                    length: Some(0.75),
                    ..Default::default()
                },
            }],
            true,
            0.,
        )?;
        sleep(Duration::from_secs(4));
        assert!(engine.input_active() && engine.monitor_enabled() && engine.output_active());
        assert!(engine.timeline_status().playing);
        let stop = Instant::now();
        engine.stop_all();
        worst_stop = worst_stop.max(stop.elapsed());
        assert!(!engine.timeline_status().playing && engine.active().is_empty());
        engine.set_input(None)?;
        engine.set_monitor(None)?;

        sleep(Duration::from_secs(5).saturating_sub(cycle.elapsed()));
        let now = resources();
        eprintln!(
            "cycle={cycles} threads/fds/rssKiB={now:?}, blocks={}",
            call.blocks.load(Relaxed)
        );
        assert!(
            now.0 <= baseline.0 + 10 && now.1 <= baseline.1 + 10,
            "workers or files accumulating"
        );
    }
    let elapsed = start.elapsed().as_secs_f64();
    drop(engine);
    sleep(Duration::from_millis(500));
    let end = resources();
    eprintln!("elapsed={elapsed:.2}s worst_stop={worst_stop:?} before={baseline:?} after={end:?}");
    for stats in [call, monitor] {
        let blocks = stats.blocks.load(Relaxed);
        eprintln!(
            "blocks={blocks} non_silent={} invalid={} max_gap_ms={}",
            stats.signal.load(Relaxed),
            stats.invalid.load(Relaxed),
            stats.longest_ms.load(Relaxed)
        );
        assert_eq!(stats.invalid.load(Relaxed), 0);
        assert!(stats.signal.load(Relaxed) > blocks / 2 && blocks as f64 > elapsed * 65.);
    }
    assert!(end.0 <= baseline.0 + 1 && end.1 <= baseline.1 + 1);
    Ok(())
}
