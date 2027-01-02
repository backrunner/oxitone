//! FL Studio root notes: the key at which a channel sounds untransposed.

#[allow(dead_code)]
mod common;

use std::fs;
use std::path::Path;

use common::clips_flp::{import_into, PPQ};
use common::listen::{write_tones, Listener};
use common::{push_data, push_note, utf16z, wrap_flp};
use oxitone::LoadedProject;
use oxitone_importers::flp::event_ids::*;
use oxitone_importers::ImportReport;

enum Kind<'a> {
    Sampler(&'a Path),
    Plugin(&'a str),
    Layer(&'a [u16]),
}

const SYNTH: Kind = Kind::Plugin("3x Osc");

/// Import a pattern of one-beat notes `(channel, beat, key)` at 120 BPM.
fn song(
    dir: &Path,
    channels: &[(Kind, Option<u32>)],
    notes: &[(u16, u32, u16)],
) -> (LoadedProject, ImportReport) {
    let mut dt = Vec::new();
    push_data(&mut dt, EV_VERSION, b"20.9.2.2907\0");
    dt.push(EV_FINE_TEMPO);
    dt.extend_from_slice(&120_000u32.to_le_bytes());
    for (index, (kind, root)) in channels.iter().enumerate() {
        dt.extend_from_slice(&[EV_NEW_CHAN, index as u8, 0, EV_CHAN_TYPE]);
        match kind {
            Kind::Sampler(sample) => {
                dt.push(CHAN_TYPE_SAMPLER);
                push_data(
                    &mut dt,
                    EV_SAMPLE_FILENAME,
                    &utf16z(&sample.display().to_string()),
                );
            }
            Kind::Plugin(name) => {
                dt.push(CHAN_TYPE_GENERATOR);
                push_data(&mut dt, EV_DEF_PLUGIN_NAME, &utf16z(name));
            }
            Kind::Layer(children) => {
                dt.push(CHAN_TYPE_LAYER);
                for child in *children {
                    dt.push(EV_LAYER_CHILD);
                    dt.extend_from_slice(&child.to_le_bytes());
                }
            }
        }
        if let Some(root) = root {
            dt.push(EV_CHAN_ROOT_NOTE);
            dt.extend_from_slice(&root.to_le_bytes());
        }
    }
    dt.extend_from_slice(&[EV_NEW_PAT, 1, 0]);
    let mut records = Vec::new();
    for &(channel, beat, key) in notes {
        let ppq = u32::from(PPQ);
        push_note(&mut records, beat * ppq, channel, ppq, key, 100);
    }
    push_data(&mut dt, EV_PATTERN_NOTES, &records);
    import_into(dir, &wrap_flp(PPQ, &dt))
}

/// Pitches by the order of their notes, over every pattern.
fn pitches(project: &LoadedProject) -> Vec<u8> {
    let patterns = project.snapshot.patterns.iter();
    patterns.flat_map(|p| &p.notes).map(|n| n.pitch).collect()
}

fn count(report: &ImportReport, code: &str) -> usize {
    let counts = report.warning_counts.get(code);
    counts.copied().unwrap_or(0)
}

#[test]
fn a_sampler_plays_its_recording_at_the_root_note() {
    let dir = tempfile::tempdir().unwrap();
    let sample = dir.path().join("tone A#.wav");
    write_tones(&sample, &[440.0]);
    let channels = [(Kind::Sampler(&sample), Some(58))];
    let (project, _) = song(dir.path(), &channels, &[(0, 0, 58), (0, 2, 70)]);
    let audio = Listener::render(&project, dir.path());
    audio.assert_hz(0.05, 0.45, 440.0);
    audio.assert_hz(1.05, 1.45, 880.0);
    // The notes stay as written, and the root stays editable.
    assert_eq!(pitches(&project), [58, 70]);
    let source = fs::read_to_string(dir.path().join("out/src/channels.ts")).unwrap();
    assert!(source.contains("rootKey: 58"), "{source}");
}

#[test]
fn other_instruments_get_transposed_notes() {
    for (root, expected) in [(None, 60), (Some(60), 60), (Some(84), 36), (Some(48), 72)] {
        let dir = tempfile::tempdir().unwrap();
        let (project, _) = song(dir.path(), &[(SYNTH, root)], &[(0, 0, 60)]);
        assert_eq!(pitches(&project), [expected], "root {root:?}");
    }
}

/// The root of a recording is its own pitch, so an A# recording with an A# root sounds as written.
#[test]
fn stand_ins_for_recordings_play_the_written_notes() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing A#.wav");
    let channels = [
        (Kind::Sampler(&missing), Some(58)),
        (Kind::Plugin("Fruity granulizer"), Some(58)),
    ];
    let (project, report) = song(dir.path(), &channels, &[(0, 0, 60), (1, 0, 60)]);
    assert_eq!(count(&report, "IMPORT_SAMPLE_MISSING"), 1);
    assert_eq!(pitches(&project), [60, 60]);
}

#[test]
fn layered_notes_use_the_root_of_each_child() {
    let dir = tempfile::tempdir().unwrap();
    let channels = [
        (Kind::Layer(&[1, 2]), Some(48)),
        (SYNTH, Some(72)),
        (SYNTH, None),
    ];
    let (project, report) = song(dir.path(), &channels, &[(0, 0, 60)]);
    assert_eq!(pitches(&project), [48, 60]);
    assert_eq!(count(&report, "IMPORT_LAYER_ROOT_NOTE_IGNORED"), 1);
}

#[test]
fn notes_pushed_out_of_range_keep_their_pitch_class() {
    let dir = tempfile::tempdir().unwrap();
    let channels = [(SYNTH, Some(84)), (SYNTH, Some(36))];
    let notes = [(0, 0, 5), (0, 1, 24), (1, 0, 103), (1, 1, 110)];
    let (project, report) = song(dir.path(), &channels, &notes);
    // -19 becomes 5, and 134 becomes 122.
    assert_eq!(pitches(&project), [5, 0, 127, 122]);
    assert_eq!(count(&report, "IMPORT_NOTE_RANGE_FOLDED"), 1);
}
