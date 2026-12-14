use super::*;
use crate::{input::NullInput, output::NullOutput};
use std::sync::mpsc;
use std::time::Instant;

struct Sink {
    blocks: Arc<AtomicU32>,
    wait: Option<mpsc::Receiver<()>>,
    fail: bool,
}

impl AudioOutput for Sink {
    fn start(&mut self) -> Result<()> {
        Ok(())
    }
    fn push(&mut self, _: &[f32]) -> Result<()> {
        self.blocks.fetch_add(1, Ordering::Relaxed);
        if let Some(rx) = self.wait.take() {
            let _ = rx.recv_timeout(Duration::from_secs(5));
        }
        anyhow::ensure!(!self.fail, "unplugged");
        Ok(())
    }
    fn stop(&mut self) {}
    fn latency_hint_ms(&self) -> u32 {
        0
    }
}

fn until(check: impl Fn() -> bool) {
    let started = Instant::now();
    while !check() {
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "device failed to progress"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

fn sink(
    blocks: &Arc<AtomicU32>,
    wait: Option<mpsc::Receiver<()>>,
    fail: bool,
) -> Box<dyn AudioOutput> {
    Box::new(Sink {
        blocks: blocks.clone(),
        wait,
        fail,
    })
}

#[test]
fn blocked_monitor_cannot_pause_call_or_replacement() {
    let (release, wait) = mpsc::channel();
    let call = Arc::default();
    let monitor = Arc::default();
    let engine = Engine::new(BusFormat::default(), sink(&call, None, false));
    engine
        .set_monitor(Some(sink(&monitor, Some(wait), false)))
        .unwrap();
    until(|| monitor.load(Ordering::Relaxed) > 0);
    let before = call.load(Ordering::Relaxed);
    engine.set_monitor(None).unwrap();
    until(|| call.load(Ordering::Relaxed) >= before + 8);
    engine.set_monitor(Some(Box::new(NullOutput))).unwrap();
    release.send(()).unwrap();
    assert!(engine.monitor_enabled());
}

#[test]
fn stalled_call_is_detached_without_interrupting_monitor() {
    let (release, wait) = mpsc::channel();
    let monitor = Arc::default();
    let engine = Engine::new(
        BusFormat::default(),
        sink(&Arc::default(), Some(wait), false),
    );
    engine
        .set_monitor(Some(sink(&monitor, None, false)))
        .unwrap();
    until(|| !engine.output_active());
    assert!(monitor.load(Ordering::Relaxed) > 8);
    engine.set_output(Box::new(NullOutput)).unwrap();
    release.send(()).unwrap();
    assert!(engine.output_active());
}

#[test]
fn failed_outputs_report_offline_and_can_reopen() {
    let engine = Engine::new(BusFormat::default(), sink(&Arc::default(), None, true));
    engine
        .set_monitor(Some(sink(&Arc::default(), None, true)))
        .unwrap();
    until(|| !engine.output_active() && !engine.monitor_enabled());
    engine.set_output(Box::new(NullOutput)).unwrap();
    engine.set_monitor(Some(Box::new(NullOutput))).unwrap();
    assert!(engine.output_active() && engine.monitor_enabled());
}

#[test]
fn empty_input_times_out_and_resets_sidetone() {
    let engine = Engine::new(BusFormat::default(), Box::new(NullOutput));
    engine.set_monitor(Some(Box::new(NullOutput))).unwrap();
    engine.set_input(Some(Box::new(NullInput))).unwrap();
    assert!(engine.set_sidetone(true));
    engine.input.lock().unwrap().last_data = Instant::now() - Duration::from_secs(4);
    until(|| !engine.input_active());
    assert!(!engine.sidetone.load(Ordering::Relaxed));
    engine.set_input(Some(Box::new(NullInput))).unwrap();
    assert!(engine.input_active());
}
