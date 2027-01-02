//! One track written to one file, and the cost of tracks that are turned off afterwards.
mod common;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use common::*;
use oxitone_core::wire::{
    ProjectSnapshot, SampleFormat, SampleRef, TempoSync, TrackMixdown, TrackTap,
};
use oxitone_graph::{
    ChannelLayout, HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance,
    PluginKind, PluginRegistry, ProcessContext,
};
use oxitone_render::{
    builtin_registry, render_audio, RenderGraph, RenderGraphOptions, RenderOptions, RenderReport,
    SampleStore, StemMode,
};

/// Bass on a delay bus and lead on a compressed master: a mix where the tap point matters.
fn song() -> ProjectSnapshot {
    let mut s = base_snapshot();
    for (name, pitch, start) in [("bass", 40, 0), ("lead", 67, 1)] {
        let clip = format!("pcl_{name}");
        s.patterns.push(pattern(
            &format!("pat_{name}"),
            (4, 1),
            vec![note(pitch, (start, 1), (1, 1), 0.8)],
        ));
        s.pattern_clips.push(pattern_clip(
            &clip,
            &format!("pat_{name}"),
            &format!("trk_{name}"),
            (0, 1),
            (4, 1),
        ));
        s.tracks.push(track(
            &format!("trk_{name}"),
            &[&format!("chn_{name}")],
            &[&clip],
            &[],
        ));
        let mut strip = channel(
            &format!("chn_{name}"),
            "mix_fx",
            wavetable_ref(&[("level", 0.5)]),
            vec![effect_ref("oxitone.eq", &[])],
        );
        strip.level = 0.5;
        s.channels.push(strip);
    }
    let mut delay = effect_ref("oxitone.delay", &[("timeBeats", 0.5)]);
    delay.mix = Some(0.4);
    s.mixer_channels
        .push(mixer_channel("mix_fx", vec![delay], vec![]));
    s.mixer_channels
        .push(mixer_channel("mix_master", vec![], vec![]));
    s
}

fn read(path: &str) -> [Vec<f32>; 2] {
    let bytes = std::fs::read(path).unwrap();
    let data = bytes.windows(4).position(|w| w == b"data").unwrap() + 8;
    let mut out = [Vec::new(), Vec::new()];
    for frame in bytes[data..].chunks_exact(8) {
        for (side, sample) in out.iter_mut().zip(frame.chunks_exact(4)) {
            side.push(f32::from_le_bytes(sample.try_into().unwrap()));
        }
    }
    out
}

fn options(name: &str) -> RenderOptions {
    RenderOptions::new(out_dir("track-mixdown").join(format!("{name}.wav")))
}

fn render(s: &ProjectSnapshot, options: &RenderOptions) -> RenderReport {
    render_audio(
        s,
        &builtin_registry().unwrap(),
        &SampleStore::new(None),
        options,
    )
    .unwrap()
}

fn mixdown(s: &ProjectSnapshot, name: &str, track: &str, tap: Option<TrackTap>) -> [Vec<f32>; 2] {
    let mut options = options(name);
    options.track = Some(TrackMixdown {
        id: track.into(),
        tap,
    });
    let report = render(s, &options);
    assert_eq!(report.files.len(), 1);
    assert_eq!(report.files[0].stem.as_deref(), Some(track));
    read(&report.files[0].path)
}

fn peak(audio: &[Vec<f32>; 2]) -> f32 {
    audio.iter().flatten().fold(0.0, |p, x| p.max(x.abs()))
}

fn difference(a: &[Vec<f32>; 2], b: &[Vec<f32>; 2]) -> f32 {
    assert_eq!(a[0].len(), b[0].len());
    let pairs = a.iter().flatten().zip(b.iter().flatten());
    pairs.fold(0.0, |d, (x, y)| d.max((x - y).abs()))
}

#[test]
fn playing_the_file_on_the_same_bus_replaces_the_track() {
    let s = song();
    let original = read(&render(&s, &options("original")).files[0].path);
    let file = mixdown(&s, "bass", "trk_bass", None);
    assert!(peak(&file) > 0.05);
    assert_eq!(
        file[0].len(),
        original[0].len(),
        "the file covers the project"
    );

    let path = out_dir("track-mixdown").join("bass.wav");
    let mut replaced = s.clone();
    replaced.tracks[0].enabled = Some(false);
    replaced.samples.push(SampleRef {
        id: "smp_bass".into(),
        asset_uri: path.display().to_string(),
        sha256: oxitone_samples::sha256_hex(&std::fs::read(&path).unwrap()),
        format: SampleFormat::Wav,
        sample_rate: 48_000,
        channels: 2,
        frames: file[0].len() as u64,
        edits: None,
        musical_length_beats: None,
        provenance: None,
    });
    let mut clip = sample_clip("scl_bass", "smp_bass", "trk_audio", None);
    clip.tempo_sync = Some(TempoSync::Off);
    replaced.sample_clips.push(clip);
    replaced
        .tracks
        .push(track("trk_audio", &["chn_audio"], &[], &["scl_bass"]));
    replaced
        .channels
        .push(channel("chn_audio", "mix_fx", wavetable_ref(&[]), vec![]));
    let bounced = read(&render(&replaced, &options("bounced")).files[0].path);
    let delta = difference(&original, &bounced);
    assert!(delta < 1e-4, "the mix moved by {delta}");
}

#[test]
fn master_tap_hears_the_bus_and_mixer_tap_does_not() {
    let s = song();
    let dry = mixdown(&s, "lead-dry", "trk_lead", None);
    let wet = mixdown(&s, "lead-wet", "trk_lead", Some(TrackTap::Master));
    // The note is over after beat 2. Only the delay still sounds half a beat later.
    let late = 60_000..70_000;
    let level = |audio: &[Vec<f32>; 2]| {
        audio[0][late.clone()]
            .iter()
            .fold(0.0f32, |p, x| p.max(x.abs()))
    };
    assert!(
        level(&wet) > 0.01,
        "no delay in the master file: {}",
        level(&wet)
    );
    assert!(
        level(&dry) < 0.001,
        "delay in the mixer file: {}",
        level(&dry)
    );
}

#[test]
fn the_files_of_all_tracks_add_up_to_the_mixer_input() {
    let mut s = song();
    s.mixer_channels[0].inserts.clear();
    let mut master = options("sum-master");
    master.master_limiter = false;
    let whole = read(&render(&s, &master).files[0].path);
    let bass = mixdown(&s, "sum-bass", "trk_bass", None);
    let mut sum = mixdown(&s, "sum-lead", "trk_lead", None);
    for (out, add) in sum.iter_mut().flatten().zip(bass.iter().flatten()) {
        *out += add;
    }
    assert!(difference(&whole, &sum) < 1e-5);
}

#[test]
fn a_delayed_channel_is_written_in_time() {
    let mut s = song();
    s.channels[0].effect_chain.clear();
    let plain = mixdown(&s, "aligned-plain", "trk_bass", None);
    let mut late = effect_ref("oxitone.limiter", &[]);
    late.bypass = Some(true);
    s.channels[0].effect_chain.push(late);
    let graph = RenderGraph::compile(
        &s,
        &builtin_registry().unwrap(),
        &SampleStore::new(None),
        &RenderGraphOptions {
            master_limiter: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(
        graph.graph_latency_frames() > 0,
        "the fixture needs latency"
    );
    let aligned = mixdown(&s, "aligned-late", "trk_bass", None);
    assert!(difference(&plain, &aligned) < 1e-6);
}

#[test]
fn automation_on_other_tracks_still_shapes_the_track() {
    let mut s = song();
    s.automation = serde_json::from_value(serde_json::json!([{
        "id": "auto_level", "playback": "playlist",
        "target": { "entityId": "chn_bass", "parameterId": "level" },
        "source": { "kind": "constant", "value": 0.05 },
    }]))
    .unwrap();
    s.automation_clips = serde_json::from_value(serde_json::json!([{
        "id": "acl_level", "laneId": "auto_level", "trackId": "trk_auto",
        "startBeat": { "numerator": 0, "denominator": 1 }, "durationBeats": { "numerator": 4, "denominator": 1 },
    }]))
    .unwrap();
    s.tracks.push(track("trk_auto", &[], &[], &[]));
    // Measure the held note once the 20 ms fader smoothing has settled.
    let held = |audio: [Vec<f32>; 2]| peak(&audio.map(|side| side[12_000..24_000].to_vec()));
    let quiet = held(mixdown(&s, "automated", "trk_bass", None));
    let mut stems = options("automated-stems");
    stems.stems = StemMode::Tracks;
    let report = render(&s, &stems);
    let stem = report
        .files
        .iter()
        .find(|f| f.stem.as_deref() == Some("trk_bass"))
        .unwrap();
    let stem = held(read(&stem.path));

    // Turning the automation track off is the only thing that restores the fader.
    s.tracks[2].enabled = Some(false);
    let loud = held(mixdown(&s, "unautomated", "trk_bass", None));
    assert!(quiet < loud * 0.3, "mixdown {quiet} vs {loud}");
    assert!(stem < loud * 0.3, "stem {stem} vs {loud}");
}

#[test]
fn a_named_track_ignores_its_own_switches_and_solo_elsewhere() {
    let s = song();
    let expected = mixdown(&s, "switch-on", "trk_bass", None);
    let mut off = s.clone();
    off.tracks[0].enabled = Some(false);
    off.tracks[0].mute = Some(true);
    off.tracks[1].solo = Some(true);
    assert_eq!(
        difference(&expected, &mixdown(&off, "switch-off", "trk_bass", None)),
        0.0
    );
    let mut soloed = options("switch-solo");
    soloed.respect_solo = true;
    soloed.track = Some(TrackMixdown {
        id: "trk_bass".into(),
        tap: None,
    });
    let file = read(&render(&off, &soloed).files[0].path);
    assert_eq!(difference(&expected, &file), 0.0);
}

#[test]
fn conflicting_requests_are_refused_before_writing() {
    let s = song();
    let fail = |change: &dyn Fn(&mut RenderOptions)| {
        let mut options = options("refused");
        let _ = std::fs::remove_file(&options.path);
        options.track = Some(TrackMixdown {
            id: "trk_bass".into(),
            tap: None,
        });
        change(&mut options);
        let registry = builtin_registry().unwrap();
        let error = render_audio(&s, &registry, &SampleStore::new(None), &options).unwrap_err();
        assert!(!options.path.exists());
        (error.code, error.path.unwrap())
    };
    let code = oxitone_core::codes::INVALID_PROJECT;
    assert_eq!(
        fail(&|o| o.stems = StemMode::Tracks),
        (code, "$.stems".into())
    );
    assert_eq!(
        fail(&|o| o.include_metronome = true),
        (code, "$.includeMetronome".into())
    );
    assert_eq!(
        fail(&|o| o.track.as_mut().unwrap().id = "trk_gone".into()),
        (code, "$.track.id".into())
    );
}

/// An instrument that counts how often it runs and always sounds.
struct Drone {
    descriptor: PluginDescriptor,
    blocks: Arc<AtomicUsize>,
}

impl Plugin for Drone {
    fn descriptor(&self) -> &PluginDescriptor {
        &self.descriptor
    }
    fn create(&self, _: &HostContext) -> Box<dyn PluginInstance> {
        struct Instance(Arc<AtomicUsize>);
        impl PluginInstance for Instance {
            fn prepare(&mut self, _: f64, _: u32) {}
            fn process(&mut self, ctx: &mut ProcessContext<'_>) {
                self.0.fetch_add(1, Ordering::Relaxed);
                for out in ctx.outputs.iter_mut() {
                    out[..ctx.frames].fill(0.01);
                }
            }
            fn reset(&mut self) {}
            fn tail_frames(&self) -> u64 {
                0
            }
            fn latency_frames(&self) -> u64 {
                0
            }
        }
        Box::new(Instance(self.blocks.clone()))
    }
}

fn drone_registry() -> (PluginRegistry, Arc<AtomicUsize>) {
    let blocks = Arc::new(AtomicUsize::new(0));
    let mut registry = builtin_registry().unwrap();
    let descriptor = PluginDescriptor {
        plugin_id: "fixture.drone".into(),
        plugin_version: "1.0.0".into(),
        kind: PluginKind::Instrument,
        input_layout: ChannelLayout::None,
        output_layout: ChannelLayout::Stereo,
        parameters: vec![],
        capabilities: PluginCapabilities::default(),
        resources: vec![],
        state_schema: None,
        max_polyphony: Some(1),
    };
    registry
        .register(Arc::new(Drone {
            descriptor,
            blocks: blocks.clone(),
        }))
        .unwrap();
    (registry, blocks)
}

#[test]
fn a_disabled_track_stops_running_and_a_muted_one_stays_ready() {
    let (registry, blocks) = drone_registry();
    let mut s = song();
    s.channels[1].instrument.plugin_id = "fixture.drone".into();
    s.channels[1].instrument.parameters = BTreeMap::new();
    let run = |s: &ProjectSnapshot, name: &str| {
        blocks.store(0, Ordering::Relaxed);
        let store = SampleStore::new(None);
        let report = render_audio(s, &registry, &store, &options(name)).unwrap();
        (blocks.load(Ordering::Relaxed), read(&report.files[0].path))
    };
    assert!(run(&s, "drone-on").0 > 0);
    s.tracks[1].mute = Some(true);
    assert!(run(&s, "drone-muted").0 > 0);
    s.tracks[1].enabled = Some(false);
    let (count, disabled) = run(&s, "drone-off");
    assert_eq!(count, 0, "a disabled track still ran its instrument");

    // A channel shared with an enabled track keeps running.
    let mut shared = s.clone();
    shared.tracks[0].channel_ids.push("chn_lead".into());
    assert!(run(&shared, "drone-shared").0 > 0);

    // The rest of the project is untouched.
    s.tracks.remove(1);
    s.channels.remove(1);
    s.pattern_clips.remove(1);
    let (_, absent) = run(&s, "drone-absent");
    assert_eq!(difference(&disabled, &absent), 0.0);
}

#[test]
fn a_track_mixdown_leaves_other_instruments_out() {
    let (registry, blocks) = drone_registry();
    let mut s = song();
    s.channels[1].instrument.plugin_id = "fixture.drone".into();
    s.channels[1].instrument.parameters = BTreeMap::new();
    for tap in [TrackTap::MixerInput, TrackTap::Master] {
        let mut options = options("without-drone");
        options.track = Some(TrackMixdown {
            id: "trk_bass".into(),
            tap: Some(tap),
        });
        render_audio(&s, &registry, &SampleStore::new(None), &options).unwrap();
        assert_eq!(blocks.load(Ordering::Relaxed), 0);
    }
}
