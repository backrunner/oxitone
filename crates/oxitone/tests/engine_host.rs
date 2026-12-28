mod common;

use oxitone::{
    codes, list_output_devices, resolve_beat_duration, MidiExportOptions, PlayRequest, Position,
    RenderOptions, TransportState,
};

#[test]
fn simulated_playback_hotswap_and_parameters() {
    let mut engine = common::simulated_engine();
    let early = engine.play(PlayRequest::default());
    assert_eq!(early.unwrap_err().code, codes::INVALID_PROJECT);

    let snap = common::playable_snapshot("oxitone.wavetable", "1.0.0");
    engine.compile(&snap).unwrap();
    assert_eq!(engine.last_revision(), Some(1));

    // Pre-play seek and seconds resolution.
    let pre_seek = engine.seek(Position::Seconds(1.0)).unwrap();
    assert_eq!(pre_seek.state, TransportState::Stopped);
    assert_eq!(pre_seek.cursor, 48_000);

    let bad_seek = engine.seek(Position::Seconds(-1.0)).unwrap_err();
    assert_eq!(bad_seek.code, codes::INVALID_PROJECT);

    let playing = engine
        .play(PlayRequest {
            from: Some(Position::Frame(0)),
            loop_region: None,
        })
        .unwrap();
    assert_eq!(playing.state, TransportState::Playing);
    assert_eq!(playing.cursor, 0);

    let latency = engine.output_latency().unwrap();
    assert_eq!(latency.project_sample_rate, f64::from(snap.sample_rate));
    assert_eq!(latency.device_sample_rate, latency.project_sample_rate);
    assert!(latency.frames > 0);
    assert_eq!(
        latency.frames,
        latency.ring
            + latency.resampler
            + latency.device_buffer
            + latency.safety_offset
            + latency.device_latency
    );

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let diag = loop {
        let diag = engine.diagnostics().unwrap();
        if diag.snapshot.blocks > 0 || std::time::Instant::now() >= deadline {
            break diag;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    assert!(diag.snapshot.blocks > 0);
    assert_eq!(diag.snapshot.xruns, 0);

    // Hot-swap updated snapshot while playing.
    let mut snap2 = snap.clone();
    snap2.revision = 2;
    engine.compile(&snap2).unwrap();
    assert_eq!(engine.last_revision(), Some(2));

    let sought = engine.seek(Position::Beat(common::beat(1, 1))).unwrap();
    assert_eq!(sought.cursor, 24_000);

    engine
        .set_parameter("chn_a", "level", 0.5, Some(24_000))
        .unwrap();
    assert_eq!(
        engine
            .set_parameter("chn_ghost", "level", 0.5, None)
            .unwrap_err()
            .code,
        codes::AUTOMATION_TARGET_INVALID
    );

    let paused = engine.pause().unwrap();
    assert_eq!(paused.state, TransportState::Paused);
    let stopped = engine.stop().unwrap();
    assert_eq!(stopped.state, TransportState::Stopped);
    assert_eq!(stopped.cursor, 0);
}

#[test]
fn wav_render_midi_export_timing_and_devices() {
    let mut engine = common::simulated_engine();
    let snap = common::playable_snapshot("oxitone.wavetable", "1.0.0");
    engine.compile(&snap).unwrap();

    let dir = common::temp_dir("host-export");
    let wav_a = dir.join("a.wav");
    let wav_b = dir.join("b.wav");
    let report = engine
        .render_wav(&snap, &RenderOptions::new(&wav_a), None)
        .unwrap();
    assert_eq!(report.files.len(), 1);
    assert!(report.files[0].duration_seconds > 1.9);

    engine
        .render_wav(&snap, &RenderOptions::new(&wav_b), None)
        .unwrap();
    assert_eq!(
        std::fs::read(&wav_a).unwrap(),
        std::fs::read(&wav_b).unwrap()
    );

    let midi_path = dir.join("out.mid");
    let midi = engine
        .export_midi(
            &snap,
            &MidiExportOptions {
                path: Some(midi_path.display().to_string()),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(midi.diagnostics.note_track_count >= 1);
    assert_eq!(std::fs::read(&midi_path).unwrap(), midi.bytes);

    let beats = resolve_beat_duration(&snap, common::beat(0, 1), 1.0).unwrap();
    assert_eq!(beats, common::beat(2, 1));

    #[cfg(target_os = "macos")]
    {
        let devices = list_output_devices().unwrap();
        assert!(!devices.is_empty());
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn recompilation_preserves_preplay_time_at_a_new_rate() {
    let mut engine = common::simulated_engine();
    let mut snap = common::playable_snapshot("oxitone.wavetable", "1.0.0");
    engine.compile(&snap).unwrap();
    engine.seek(Position::Frame(48_001)).unwrap();
    for (rate, expected) in [(96_000, 96_002), (44_100, 44_101), (48_000, 48_001)] {
        snap.revision += 1;
        snap.sample_rate = rate;
        engine.compile(&snap).unwrap();
        assert_eq!(engine.pause().unwrap().cursor, expected);
    }
}
