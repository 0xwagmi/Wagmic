//! One bounded handoff per device. No driver call or join on the render clock.
use super::*;
use std::time::Instant;

#[derive(Default)]
pub(super) struct Lane {
    feed: Mutex<Option<Feed>>,
    workers: Arc<AtomicU32>,
}

struct Feed {
    producer: rtrb::Producer<f32>,
    worker: thread::Thread,
    live: Arc<AtomicBool>,
    full_since: Option<Instant>,
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.live.store(false, Ordering::Release);
        self.worker.unpark();
    }
}

struct Permit(Arc<AtomicU32>);
impl Drop for Permit {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

impl Lane {
    pub(super) fn replace(&self, output: Option<Box<dyn AudioOutput>>, block: usize) -> Result<()> {
        let Some(mut output) = output else {
            self.feed.lock().unwrap().take();
            return Ok(());
        };
        // Even a driver that never returns cannot leak unlimited threads on retries.
        let permit = Permit(self.workers.clone());
        anyhow::ensure!(
            self.workers.fetch_add(1, Ordering::Relaxed) < 4,
            "Audio device still shutting down"
        );
        output.start()?;
        let (producer, mut consumer) = rtrb::RingBuffer::new(block * 3);
        let live = Arc::new(AtomicBool::new(true));
        let running = live.clone();
        let handle = thread::Builder::new()
            .name("audio-sink".into())
            .spawn(move || {
                let _permit = permit;
                let mut buf = vec![0.0; block];
                while running.load(Ordering::Acquire) {
                    if consumer.pop_entire_slice(&mut buf).is_err() {
                        thread::park();
                        continue;
                    }
                    if let Err(e) = output.push(&buf) {
                        log::warn!("[audio] output disconnected: {e}");
                        break;
                    }
                }
                running.store(false, Ordering::Release);
                output.stop();
            })?;
        *self.feed.lock().unwrap() = Some(Feed {
            producer,
            worker: handle.thread().clone(),
            live,
            full_since: None,
        });
        Ok(())
    }

    pub(super) fn active(&self) -> bool {
        self.feed
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|f| f.live.load(Ordering::Acquire))
    }

    pub(super) fn submit(&self, buf: &[f32]) {
        let Ok(mut slot) = self.feed.try_lock() else {
            return;
        };
        let Some(feed) = slot.as_mut() else { return };
        if !feed.live.load(Ordering::Acquire) || feed.producer.is_abandoned() {
            slot.take();
        } else if feed.producer.push_entire_slice(buf).is_ok() {
            feed.full_since = None;
            feed.worker.unpark();
        } else if feed.full_since.get_or_insert_with(Instant::now).elapsed()
            >= Duration::from_secs(1)
        {
            log::warn!("[audio] stalled output detached");
            slot.take();
        }
    }
}
