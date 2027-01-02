//! FL Studio audio clips with time stretching and pitch shifting.

#[allow(dead_code)]
mod common;

use std::fs;

use common::clips_flp::{flp_with_sounds, import_into, seconds, Clip, Sound, Stretch};
use common::listen::{write_tones, Listener};
use oxitone::LoadedProject;
use oxitone_core::wire::TempoSync;
use oxitone_importers::ImportReport;

/// FL's "Auto" stretch mode.
const AUTO: i32 = 5;
const RESAMPLE: i32 = 0;
/// TIME for four beats at 96 PPQ.
const FOUR_BEATS: i32 = 768;

struct Song {
    dir: tempfile::TempDir,
    project: LoadedProject,
    report: ImportReport,
    audio: Listener,
}

/// Import and render the tones at 120 BPM, or under `tempo`.
fn song(stretch: Stretch, placements: &[(u32, u32, Option<f32>)], tempo: &[Clip]) -> Song {
    let dir = tempfile::tempdir().unwrap();
    let sample = dir.path().join("tones.wav");
    write_tones(&sample, &[440.0, 880.0]);
    let sound = Sound::Stretched {
        sample: &sample,
        stretch,
        placements,
    };
    let bytes = flp_with_sounds(120.0, None, tempo, &[sound]);
    let (project, report) = import_into(dir.path(), &bytes);
    let audio = Listener::render(&project, dir.path());
    Song {
        dir,
        project,
        report,
        audio,
    }
}

#[test]
fn a_stretched_clip_lasts_its_beats_at_the_same_pitch() {
    let stretch = Stretch {
        time: FOUR_BEATS,
        cents: 0,
        mode: AUTO,
    };
    // The one-second sample spans four beats, two seconds, from beat 4.
    let song = song(stretch, &[(384, 384, None)], &[]);
    song.audio.assert_hz(2.1, 2.9, 440.0);
    song.audio.assert_hz(3.1, 3.9, 880.0);
}

#[test]
fn a_cut_clip_keeps_the_speed_of_the_whole_sample() {
    let stretch = Stretch {
        time: FOUR_BEATS,
        cents: 0,
        mode: AUTO,
    };
    // The first beat, then a beat from half a second into the sample: its second tone.
    let placements = [(0, 96, None), (192, 96, Some(500.0))];
    let song = song(stretch, &placements, &[]);
    song.audio.assert_hz(0.05, 0.45, 440.0);
    song.audio.assert_hz(1.05, 1.45, 880.0);
}

#[test]
fn pitch_changes_without_the_length() {
    for time in [FOUR_BEATS, 0] {
        let stretch = Stretch {
            time,
            cents: 700,
            mode: AUTO,
        };
        // Without a TIME setting the sample keeps its own second.
        let length = if time == 0 { 1.0 } else { 2.0 };
        let song = song(stretch, &[(0, 384, None)], &[]);
        let fifth = (700.0f64 / 1200.0).exp2();
        song.audio
            .assert_hz(0.05, 0.5 * length - 0.05, 440.0 * fifth);
        song.audio
            .assert_hz(0.5 * length + 0.05, length - 0.05, 880.0 * fifth);
        song.audio.assert_silent_after(length + 0.1);
    }
}

#[test]
fn resample_mode_plays_like_tape() {
    let stretch = Stretch {
        time: FOUR_BEATS,
        cents: 0,
        mode: RESAMPLE,
    };
    let song = song(stretch, &[(0, 384, None)], &[]);
    song.audio.assert_hz(0.1, 0.9, 220.0);
    song.audio.assert_hz(1.1, 1.9, 440.0);
}

#[test]
fn a_stretched_clip_follows_tempo_automation() {
    let stretch = Stretch {
        time: FOUR_BEATS,
        cents: 0,
        mode: AUTO,
    };
    let ramp = Clip::tempo(&[(0.0, 0.0, 0.0, 0), (8.0, 1.0, 0.0, 0)], &[(0, 768, None)]);
    let song = song(stretch, &[(384, 384, None)], &[ramp]);
    let at = |beat: f64| seconds(&song.project.snapshot, 0.0, beat);
    song.audio.assert_hz(at(4.0) + 0.05, at(6.0) - 0.05, 440.0);
    song.audio.assert_hz(at(6.0) + 0.05, at(8.0) - 0.05, 880.0);
}

#[test]
fn an_extreme_stretch_falls_back_to_tape_speed() {
    let stretch = Stretch {
        time: 10 * FOUR_BEATS,
        cents: 0,
        mode: AUTO,
    };
    let song = song(stretch, &[(0, 384, None)], &[]);
    let clip = &song.project.snapshot.sample_clips[0];
    assert_eq!(clip.tempo_sync, Some(TempoSync::Repitch));
    assert!(song
        .report
        .warning_counts
        .contains_key("IMPORT_STRETCH_OUT_OF_RANGE"));
}

#[test]
fn generated_source_keeps_the_window_and_the_length() {
    let stretch = Stretch {
        time: FOUR_BEATS,
        cents: -200,
        mode: AUTO,
    };
    let song = song(stretch, &[(0, 96, None)], &[]);
    let snapshot = &song.project.snapshot;
    assert_eq!(
        snapshot.samples.len(),
        1,
        "the unstretched sample is unused"
    );
    assert_eq!(song.report.summary.samples, 1);
    let source =
        |name: &str| fs::read_to_string(song.dir.path().join("out/src").join(name)).unwrap();
    assert!(source("channels.ts").contains("musicalLengthBeats: 4,"));
    let arrangement = source("arrangement.ts");
    assert!(
        arrangement.contains("sourceOffsetBeats: 0"),
        "{arrangement}"
    );
    assert!(arrangement.contains("tempoSync: \"stretch\""));
}

#[test]
fn a_plain_clip_is_left_alone() {
    let stretch = Stretch {
        time: 0,
        cents: 0,
        mode: AUTO,
    };
    let song = song(stretch, &[(0, 384, None)], &[]);
    let snapshot = &song.project.snapshot;
    assert_eq!(snapshot.sample_clips[0].tempo_sync, Some(TempoSync::Off));
    assert_eq!(snapshot.samples[0].musical_length_beats, None);
    song.audio.assert_hz(0.05, 0.45, 440.0);
}
