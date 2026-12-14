//! Admission for work that can outlive the UI command that requested it.
use super::*;
use crate::mixer::Retrigger;
use crate::stream::StreamVoice;
use crate::timeline::{Clip, TimelineStatus};
use std::path::PathBuf;

// Bound slow opens separately from live voices. Leave room for transport
// requests even when a pad is being auto-repeated.
const MAX_OPENING: u64 = 32;
const RESERVED: u64 = 4;

pub struct PlaybackRequest {
    engine: Arc<Engine>,
    generation: u64,
    protected: bool,
}

#[cfg(test)]
mod tests;

impl Drop for PlaybackRequest {
    fn drop(&mut self) {
        self.engine.opening.fetch_sub(1, Ordering::Relaxed);
    }
}

impl Engine {
    /// Take this ticket BEFORE queueing a worker, probing files or resolving URLs.
    pub fn request(self: &Arc<Self>, protected: bool) -> Result<PlaybackRequest> {
        let generation = self.generation.load(Ordering::Acquire);
        let limit = if protected {
            MAX_OPENING
        } else {
            MAX_OPENING - RESERVED
        };
        if self.opening.fetch_add(1, Ordering::Relaxed) >= limit {
            self.opening.fetch_sub(1, Ordering::Relaxed);
            anyhow::bail!("Too many sounds loading at once");
        }
        Ok(PlaybackRequest {
            engine: self.clone(),
            generation,
            protected,
        })
    }

    pub(crate) fn prune_finished(&self, ids: &mut Vec<(String, VoiceId)>) {
        let mixer = self.mixer.lock().unwrap();
        ids.retain(|(_, id)| mixer.contains(*id));
    }
}

impl PlaybackRequest {
    pub fn play(
        self,
        key: String,
        label: String,
        pcm: Arc<Pcm>,
        gain: f32,
        looped: bool,
        route: Route,
    ) -> Result<VoiceId> {
        let mut mixer = self.engine.mixer.lock().unwrap();
        self.check()?;
        let id = self.engine.next_id.fetch_add(1, Ordering::Relaxed);
        mixer.add(id, key, label, pcm, gain, looped, route)?;
        Ok(id)
    }

    fn check(&self) -> Result<()> {
        anyhow::ensure!(
            self.generation == self.engine.generation.load(Ordering::Acquire),
            "Playback cancelled"
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn commit(
        &self,
        key: String,
        label: String,
        voice: StreamVoice,
        gain: f32,
        looped: bool,
        route: Route,
        retrigger: Retrigger,
    ) -> Result<VoiceId> {
        let mut mixer = self.engine.mixer.lock().unwrap();
        // Stop All uses this same lock. A late decoder can never pass the
        // check and then slip into a freshly cleared mixer.
        self.check()?;
        if retrigger != Retrigger::Layer {
            mixer.stop_key(&key);
        }
        let id = self.engine.next_id.fetch_add(1, Ordering::Relaxed);
        mixer.add_stream(id, key, label, voice, gain, looped, route, self.protected)?;
        Ok(id)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn play_file(
        self,
        key: String,
        label: String,
        path: PathBuf,
        gain: f32,
        looped: bool,
        route: Route,
        retrigger: Retrigger,
    ) -> Result<Option<VoiceId>> {
        if retrigger == Retrigger::Toggle {
            let mut mixer = self.engine.mixer.lock().unwrap();
            self.check()?;
            if mixer.stop_key(&key) != 0 {
                return Ok(None);
            }
        }
        self.check()?;
        let voice = crate::stream::spawn(path, self.engine.format, looped)?;
        self.commit(key, label, voice, gain, looped, route, retrigger)
            .map(Some)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn play_url_stream(
        self,
        key: String,
        label: String,
        url: String,
        gain: f32,
        looped: bool,
        route: Route,
        cache: Option<PathBuf>,
    ) -> Result<(VoiceId, Duration)> {
        self.check()?;
        let (voice, took) = crate::stream::spawn_url(
            url,
            self.engine.format,
            looped,
            Duration::from_secs(6),
            cache,
        )?;
        self.commit(key, label, voice, gain, looped, route, Retrigger::Layer)
            .map(|id| (id, took))
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn play_segment(
        self,
        key: String,
        label: String,
        path: PathBuf,
        gain: f32,
        route: Route,
        edit: crate::arrangement::Edit,
        skip: f64,
    ) -> Result<VoiceId> {
        self.check()?;
        let voice = crate::stream::segment(path, self.engine.format, false, skip, Some(edit))?;
        self.commit(key, label, voice, gain, false, route, Retrigger::Layer)
    }

    pub fn play_timeline(
        self,
        clips: Vec<Clip>,
        looped: bool,
        from: f64,
    ) -> Result<TimelineStatus> {
        self.check()?;
        let prepared = crate::timeline::prepare(&self.engine, clips, from);
        // File probing may block. Only serialize scheduler installation.
        let mut slot = self.engine.timeline.lock().unwrap();
        self.check()?;
        if let Some(old) = slot.take() {
            old.stop();
        }
        let player = crate::timeline::start(self.engine.clone(), prepared, looped, from)
            .map_err(anyhow::Error::msg)?;
        let status = player.status();
        *slot = Some(player);
        Ok(status)
    }
}
