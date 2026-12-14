use super::*;
use crate::bus::MAX_VOICES;
use crate::output::NullOutput;

fn engine() -> Arc<Engine> {
    Engine::new(BusFormat::default(), Box::new(NullOutput))
}

#[test]
fn stop_all_rejects_late_decoder_before_choking_new_voice() {
    let e = engine();
    let late = e.request(false).unwrap();
    let timeline = e.request(true).unwrap();
    let path = std::env::temp_dir().join(format!("wag-late-{}.wav", std::process::id()));
    crate::stream::tests::wav(&path, 48000);
    let voice = crate::stream::spawn(path.clone(), e.format, false).unwrap();
    e.stop_all();
    let current = e
        .play(
            "pad",
            "new",
            Arc::new(vec![0.1; 1024]),
            1.,
            true,
            Route::Mic,
        )
        .unwrap();
    let result = late.commit(
        "pad".into(),
        "old".into(),
        voice,
        1.,
        false,
        Route::Mic,
        Retrigger::Choke,
    );
    assert_eq!(result.unwrap_err().to_string(), "Playback cancelled");
    assert!(timeline.play_timeline(vec![], true, 0.).is_err());
    assert!(!e.timeline_status().playing);
    assert_eq!(e.active().len(), 1);
    assert_eq!(e.active()[0].id, current);
    let _ = std::fs::remove_file(path);
}

#[test]
fn slow_opens_are_bounded_and_errors_return_capacity() {
    let e = engine();
    let mut requests: Vec<_> = (0..MAX_OPENING - RESERVED)
        .map(|_| e.request(false).unwrap())
        .collect();
    assert!(e.request(false).is_err());
    requests.extend((0..RESERVED).map(|_| e.request(true).unwrap()));
    assert!(e.request(true).is_err());
    drop(requests);
    assert!(e
        .play_stream("bad", "bad", PathBuf::new(), 1., false, Route::Mic)
        .is_err());
    assert_eq!(e.opening.load(Ordering::Relaxed), 0);
}

#[test]
fn loop_bookkeeping_discards_finished_voice_ids() {
    let e = engine();
    let pcm = Arc::new(vec![0.1; 1024]);
    let mut ids = Vec::new();
    for round in 0..256 {
        let id = e
            .play(
                format!("timeline:{round}"),
                "clip",
                pcm.clone(),
                1.,
                true,
                Route::Both,
            )
            .unwrap();
        ids.push(("clip".to_owned(), id));
        e.prune_finished(&mut ids);
        assert_eq!(ids.len(), 1);
        assert_eq!(ids[0].1, id);
        e.stop(id);
    }
    e.prune_finished(&mut ids);
    assert!(ids.is_empty());
}

#[test]
fn rapid_streaming_preserves_music_and_latest_effects() {
    let e = engine();
    let path = std::env::temp_dir().join(format!("wag-cap-{}.wav", std::process::id()));
    crate::stream::tests::wav(&path, 48000);
    e.request(true)
        .unwrap()
        .play_file(
            "music".into(),
            "track".into(),
            path.clone(),
            1.,
            true,
            Route::Both,
            Retrigger::Layer,
        )
        .unwrap();
    for id in 0..MAX_VOICES + 8 {
        e.play_stream(id.to_string(), "pad", path.clone(), 1., true, Route::Mic)
            .unwrap();
    }
    assert_eq!(e.active().len(), MAX_VOICES);
    assert!(e.is_key_active("music"));
    assert!(!e.is_key_active("8"));
    assert!(e.is_key_active("9"));
    e.stop_all();
    assert!(e.active().is_empty());
    let _ = std::fs::remove_file(path);
}
