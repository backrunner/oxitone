//! FL Studio volume automation and trimmed audio clips.

#[allow(dead_code)]
mod common;

use std::fs;
use std::path::Path;

use common::clips_flp::{close, flp, flp_with_sounds, import, import_into, Clip, Sound};
use oxitone::{BitDepth, Engine, RenderOptions};
use oxitone_core::wire::ProjectSnapshot;
use oxitone_importers::flp::automation::{pack_channel_param, pack_mixer_param};
use oxitone_importers::flp::event_ids::*;
use oxitone_importers::flp::mixer::{fl_channel_volume_to_linear, fl_mixer_volume_to_linear};
use oxitone_transport::{CompiledAutomation, EvalContext};

const RATE: u32 = 48_000;

fn db(gain: f64) -> f64 {
    20.0 * gain.log10()
}

/// Gain the first automation lane asks for; `level` lanes span 0..2.
fn automated_gain(snapshot: &ProjectSnapshot, beat: f64) -> f64 {
    let lane = CompiledAutomation::compile(&snapshot.automation[0].source, 0).unwrap();
    2.0 * lane.value_at(beat, &EvalContext::default())
}

fn volume_clip(target: u32, points: &[(f64, f64, f32, u8)]) -> Clip {
    Clip {
        points: points.to_vec(),
        range: Some((0, 12_800)),
        placements: vec![(0, 768, None)],
        target,
    }
}

fn master_volume() -> u32 {
    pack_mixer_param(MIXER_HI_BASE_FL20, 0, 0, MIXER_LO_VOLUME)
}

#[test]
fn faders_follow_the_measured_fl_curve() {
    // FL 26 renders of one insert at several fader positions, relative to the default position.
    for (position, measured_db) in [
        (1.25, 5.6),
        (1.0, 0.0),
        (0.8, -4.72),
        (0.5, -12.7),
        (0.25, -21.71),
        (0.1, -31.34),
    ] {
        let raw = (position * 12_800.0) as i32;
        close(db(fl_mixer_volume_to_linear(raw)), measured_db, 0.02);
    }
    assert_eq!(fl_mixer_volume_to_linear(0), 0.0);
    // FL shows its default channel volume as -5.2 dB.
    close(db(fl_channel_volume_to_linear(10_000)), -5.2, 0.05);
}

#[test]
fn mixer_volume_automation_plays_at_the_fader_level() {
    // 0.8 of the control is FL's default fader position, 0 dB.
    let clip = volume_clip(
        master_volume(),
        &[(0.0, 0.8, 0.0, 0), (4.0, 0.0, 0.0, 0), (4.0, 1.0, 0.0, 0)],
    );
    let (snapshot, _) = import(&flp(120.0, None, &[clip]));
    close(automated_gain(&snapshot, 0.0), 1.0, 1e-6);
    close(automated_gain(&snapshot, 4.0), 0.0, 1e-6);
    close(db(automated_gain(&snapshot, 8.0)), 5.6, 0.02);
    // The fader moves linearly, so the level follows its curve between points too.
    for beat in [0.5, 1.3, 2.0, 3.1, 5.0, 6.2, 7.7] {
        let control = if beat < 4.0 {
            0.8 * (1.0 - beat / 4.0)
        } else {
            (beat - 4.0) / 4.0
        };
        let expected = fl_mixer_volume_to_linear((control * 16_000.0) as i32);
        // Within 0.01 dB.
        close(
            automated_gain(&snapshot, beat),
            expected,
            0.0012 * (expected + 0.1),
        );
    }
}

#[test]
fn channel_volume_automation_matches_the_knob_it_replaces() {
    let volume = 10_000;
    let level = f64::from(volume) / 12_800.0;
    let clip = volume_clip(
        pack_channel_param(1, 0),
        &[(0.0, level, 0.0, 0), (4.0, 1.0, 0.0, 0)],
    );
    let bytes = flp_with_sounds(120.0, None, &[clip], &[Sound::Synth { volume }]);
    let (snapshot, _) = import(&bytes);
    close(
        automated_gain(&snapshot, 0.0),
        snapshot.channels[0].level,
        1e-6,
    );
    close(automated_gain(&snapshot, 4.0), 1.0, 1e-6);
}

/// One second of silence with a single full-scale sample at `click_seconds`.
fn write_click(path: &Path, click_seconds: f64) {
    let frames = RATE as usize;
    let mut wav = common::make_sine_wav(0.0, frames);
    let at = 44 + 2 * (click_seconds * f64::from(RATE)).round() as usize;
    wav[at..at + 2].copy_from_slice(&i16::MAX.to_le_bytes());
    fs::write(path, wav).unwrap();
}

/// Seconds of the loudest sample in an offline render of the project.
fn rendered_click(dir: &Path, bytes: &[u8]) -> f64 {
    let (loaded, _) = import_into(dir, bytes);
    let out = dir.join("render.wav");
    let mut options = RenderOptions::new(out.clone());
    options.bit_depth = BitDepth::Float32;
    options.master_limiter = false;
    options.sample_rate = Some(RATE);
    Engine::new(None)
        .unwrap()
        .render_wav_for_project(&loaded, &options)
        .unwrap();
    let wav = fs::read(out).unwrap();
    let data = wav.windows(4).position(|w| w == b"data").unwrap() + 8;
    let loudest = wav[data..]
        .chunks_exact(8)
        .map(|frame| f32::from_le_bytes(frame[..4].try_into().unwrap()).abs())
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
    assert!(loudest.1 > 0.1, "the click is missing from the render");
    loudest.0 as f64 / f64::from(RATE)
}

#[test]
fn trimmed_audio_clips_start_at_their_millisecond_offset() {
    let dir = tempfile::tempdir().unwrap();
    let sample = dir.path().join("click.wav");
    write_click(&sample, 0.75);
    // Beat 4 at 120 BPM is two seconds in; half a second is trimmed off.
    let placements = [(384, 96, Some(500.0))];
    let sound = Sound::Audio {
        sample: &sample,
        placements: &placements,
    };
    let song = flp_with_sounds(120.0, None, &[], &[sound]);
    close(rendered_click(dir.path(), &song), 2.25, 1e-4);
}

#[test]
fn a_trim_longer_than_the_song_so_far_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let sample = dir.path().join("click.wav");
    write_click(&sample, 0.75);
    let placements = [(0, 96, Some(500.0))];
    let sound = Sound::Audio {
        sample: &sample,
        placements: &placements,
    };
    let song = flp_with_sounds(120.0, None, &[], &[sound]);
    close(rendered_click(dir.path(), &song), 0.25, 1e-4);
}

#[test]
fn trims_are_exact_under_tempo_automation() {
    let dir = tempfile::tempdir().unwrap();
    let sample = dir.path().join("click.wav");
    write_click(&sample, 0.75);
    // The tempo climbs from 60 to 180 BPM over the eight beats around the clip.
    let ramp = Clip::tempo(&[(0.0, 0.0, 0.0, 0), (8.0, 1.0, 0.0, 0)], &[(0, 768, None)]);
    let placements = [(384, 192, Some(500.0))];
    let sound = Sound::Audio {
        sample: &sample,
        placements: &placements,
    };
    let song = flp_with_sounds(120.0, None, &[ramp], &[sound]);
    let clip_start = 60.0 * 4.0 / 60.0 * 2f64.ln();
    close(rendered_click(dir.path(), &song), clip_start + 0.25, 2e-4);
}

#[test]
fn a_long_trim_does_not_outgrow_the_tempo_table() {
    let dir = tempfile::tempdir().unwrap();
    let sample = dir.path().join("click.wav");
    write_click(&sample, 0.75);
    let ramp = Clip::tempo(&[(0.0, 0.0, 0.0, 0), (8.0, 1.0, 0.0, 0)], &[(0, 768, None)]);
    let placements = [(384, 192, Some(1_800_000.0))];
    let sound = Sound::Audio {
        sample: &sample,
        placements: &placements,
    };
    let song = flp_with_sounds(120.0, None, &[ramp], &[sound]);
    let (loaded, _) = import_into(dir.path(), &song);
    let offset = loaded.snapshot.sample_clips[0].source_offset_beats.unwrap();
    // Half an hour at 180 BPM, less the beats the ramp was slower for.
    assert!((5_300.0..5_400.0).contains(&offset.to_f64()), "{offset:?}");
}
