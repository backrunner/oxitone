//! Synthetic FL projects around automation and audio clips. Byte values follow real FL 20 and
//! FL 25 projects.

use std::fs;
use std::path::Path;

use oxitone::{resolve_tempo_span, LoadedProject};
use oxitone_core::wire::ProjectSnapshot;
use oxitone_core::Beat;
use oxitone_importers::flp::automation::LINK_TARGET_TEMPO;
use oxitone_importers::flp::event_ids::*;
use oxitone_importers::{import_project, ImportOptions, ImportReport, OutputFormat};

pub const PPQ: u16 = 96;
/// MIN/MAX knobs of a tempo clip as FL creates it: 60 and 180 BPM.
const DEFAULT_TEMPO_RANGE: (i32, i32) = (1250, 4250);

/// `(beats since the previous point, value, tension, curve)`; the curve byte and tension
/// describe the segment that ends at the point.
pub type Point = (f64, f64, f32, u8);

pub struct Clip {
    pub points: Vec<Point>,
    pub range: Option<(i32, i32)>,
    /// `(start tick, length in ticks, trimmed-off beats)`
    pub placements: Vec<(u32, u32, Option<f32>)>,
    pub target: u32,
}

impl Clip {
    pub fn tempo(points: &[Point], placements: &[(u32, u32, Option<f32>)]) -> Self {
        Self {
            points: points.to_vec(),
            range: Some(DEFAULT_TEMPO_RANGE),
            placements: placements.to_vec(),
            target: LINK_TARGET_TEMPO,
        }
    }
}

/// A channel that makes sound; numbered after the automation channels.
pub enum Sound<'a> {
    Synth {
        volume: i32,
    },
    Audio {
        sample: &'a Path,
        /// `(start tick, length in ticks, trimmed-off milliseconds)`
        placements: &'a [(u32, u32, Option<f32>)],
    },
    Stretched {
        sample: &'a Path,
        stretch: Stretch,
        placements: &'a [(u32, u32, Option<f32>)],
    },
}

/// Time stretching knobs of an audio channel. `time` is in half ticks.
#[derive(Clone, Copy)]
pub struct Stretch {
    pub time: i32,
    pub cents: i32,
    pub mode: i32,
}

impl Stretch {
    /// FL 20 sampler settings up to the stretch mode.
    fn params(self) -> Vec<u8> {
        let mut params = vec![0u8; 96];
        for value in [self.time, self.cents, 0, self.mode] {
            params.extend_from_slice(&value.to_le_bytes());
        }
        params
    }
}

pub fn automation_points(points: &[Point]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&64u32.to_le_bytes());
    out.push(0);
    out.extend_from_slice(&4u32.to_le_bytes());
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&(points.len() as u32).to_le_bytes());
    for (index, &(delta, value, tension, curve)) in points.iter().enumerate() {
        out.extend_from_slice(&delta.to_le_bytes());
        out.extend_from_slice(&value.to_le_bytes());
        out.extend_from_slice(&tension.to_le_bytes());
        let tension_sign = match tension {
            _ if index == 0 => 0,
            t if t > 0.0 => 1,
            t if t < 0.0 => 0xFF,
            _ => 2,
        };
        out.extend_from_slice(&[curve, 0, 0, tension_sign]);
    }
    out.extend_from_slice(&[0u8; 112]);
    out
}

/// `saved_bpm` is where the tempo knob was left; `initial_bpm` is what FL resets it to.
pub fn flp(saved_bpm: f64, initial_bpm: Option<f64>, clips: &[Clip]) -> Vec<u8> {
    flp_with_sounds(saved_bpm, initial_bpm, clips, &[])
}

pub fn flp_with_sounds(
    saved_bpm: f64,
    initial_bpm: Option<f64>,
    clips: &[Clip],
    sounds: &[Sound],
) -> Vec<u8> {
    let mut dt = Vec::new();
    super::push_data(&mut dt, EV_VERSION, b"20.0.5.91\0");
    dt.push(EV_FINE_TEMPO);
    dt.extend_from_slice(&((saved_bpm * 1000.0) as u32).to_le_bytes());
    if let Some(bpm) = initial_bpm {
        let mut record = [0u8; 12];
        record[4..8].copy_from_slice(&LINK_TARGET_TEMPO.to_le_bytes());
        record[8..12].copy_from_slice(&((bpm * 1000.0) as u32).to_le_bytes());
        super::push_data(&mut dt, 216, &record);
    }
    for (index, clip) in clips.iter().enumerate() {
        let mut link = [0u8; 20];
        link[2..4].copy_from_slice(&(index as u16).to_le_bytes());
        link[8..12].copy_from_slice(&clip.target.to_le_bytes());
        super::push_data(&mut dt, EV_AUTOMATION_LINK, &link);
    }
    for (index, clip) in clips.iter().enumerate() {
        dt.push(EV_NEW_CHAN);
        dt.extend_from_slice(&(index as u16).to_le_bytes());
        dt.extend_from_slice(&[EV_CHAN_TYPE, CHAN_TYPE_AUTOMATION]);
        super::push_data(&mut dt, EV_DISPLAY_NAME, &super::utf16z("Tempo"));
        if let Some((min, max)) = clip.range {
            push_levels(&mut dt, min, max);
        }
        super::push_data(
            &mut dt,
            EV_AUTOMATION_CHANNELS,
            &automation_points(&clip.points),
        );
    }
    for (sound, index) in sounds.iter().zip(clips.len() as u16..) {
        dt.push(EV_NEW_CHAN);
        dt.extend_from_slice(&index.to_le_bytes());
        match sound {
            Sound::Synth { volume } => {
                dt.extend_from_slice(&[EV_CHAN_TYPE, CHAN_TYPE_GENERATOR]);
                super::push_data(&mut dt, EV_DEF_PLUGIN_NAME, &super::utf16z("3x Osc"));
                push_levels(&mut dt, 6_400, *volume);
            }
            Sound::Audio { sample, .. } | Sound::Stretched { sample, .. } => {
                dt.extend_from_slice(&[EV_CHAN_TYPE, CHAN_TYPE_AUDIO_CLIP]);
                if let Sound::Stretched { stretch, .. } = sound {
                    super::push_data(&mut dt, EV_CHAN_SAMPLER_PARAMS, &stretch.params());
                }
                let path = super::utf16z(&sample.display().to_string());
                super::push_data(&mut dt, EV_SAMPLE_FILENAME, &path);
                push_levels(&mut dt, 6_400, 12_800);
            }
        }
    }
    dt.push(EV_NEW_ARRANGEMENT);
    dt.extend_from_slice(&0u16.to_le_bytes());
    let mut items = Vec::new();
    for (index, clip) in clips.iter().enumerate() {
        for &(start, length, trimmed) in &clip.placements {
            push_item(&mut items, 32, index, start, length, trimmed);
        }
    }
    for (sound, index) in sounds.iter().zip(clips.len()..) {
        if let Sound::Audio { placements, .. } | Sound::Stretched { placements, .. } = sound {
            for &(start, length, trimmed) in *placements {
                push_item(&mut items, 32, index, start, length, trimmed);
            }
        }
    }
    super::push_data(&mut dt, EV_PLAYLIST_ITEMS, &items);
    super::wrap_flp(PPQ, &dt)
}

fn push_levels(dt: &mut Vec<u8>, first: i32, second: i32) {
    let levels: Vec<u8> = [first, second, 0, 256, 0, 0]
        .iter()
        .flat_map(|v: &i32| v.to_le_bytes())
        .collect();
    super::push_data(dt, EV_BASIC_CHAN_PARAMS, &levels);
}

/// The importer reads the start offset only; FL stores the clip's end offset after it. Records are
/// 32 bytes in FL 20 and 80 in FL 25, which adds the clip's own stretch.
pub fn push_item(
    items: &mut Vec<u8>,
    size: usize,
    channel: usize,
    start: u32,
    length: u32,
    trimmed: Option<f32>,
) {
    let end = items.len() + size;
    items.extend_from_slice(&start.to_le_bytes());
    items.extend_from_slice(&20_480u16.to_le_bytes());
    items.extend_from_slice(&(channel as u16).to_le_bytes());
    items.extend_from_slice(&length.to_le_bytes());
    items.extend_from_slice(&(499 - channel as i32).to_le_bytes());
    items.extend_from_slice(&[0, 0, 0x40, 0, 64, 100, 128, 128]);
    items.extend_from_slice(&trimmed.unwrap_or(-1.0).to_le_bytes());
    items.extend_from_slice(&(-1.0f32).to_le_bytes());
    if size > 72 {
        items.resize(end - size + 64, 0);
        items.extend_from_slice(&1.0f64.to_le_bytes());
    }
    items.resize(end, 0);
}

pub fn import(bytes: &[u8]) -> (ProjectSnapshot, ImportReport) {
    let dir = tempfile::tempdir().unwrap();
    let (loaded, report) = import_into(dir.path(), bytes);
    (loaded.snapshot, report)
}

pub fn import_into(dir: &Path, bytes: &[u8]) -> (LoadedProject, ImportReport) {
    let input = dir.join("song.flp");
    fs::write(&input, bytes).unwrap();
    let out = dir.join("out");
    let mut options = ImportOptions::new(&input, &out);
    options.output_format = OutputFormat::Both;
    options.verify = true;
    let result = import_project(&options).expect("import should succeed");
    let loaded = LoadedProject::open(&out).expect("portable project should load");
    (loaded, result.report)
}

pub fn seconds(snapshot: &ProjectSnapshot, start: f64, end: f64) -> f64 {
    let beat = |b: f64| Beat::from_f64(b).unwrap();
    let span = resolve_tempo_span(snapshot, beat(start), beat(end)).unwrap();
    span.end_seconds - span.start_seconds
}

#[track_caller]
pub fn close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "expected {expected} +/- {tolerance}, got {actual}"
    );
}
