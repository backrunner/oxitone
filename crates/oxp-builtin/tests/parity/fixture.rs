use std::collections::BTreeMap;

use oxitone::wire::{
    ChannelSpec, EffectRef, InstrumentRef, NoteSpec, PatternClipSpec, PatternSpec, TempoSegment,
    TimeSignatureSegment, TrackSpec,
};
use oxitone::{
    Beat, ChannelLayout, HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance,
    ProcessContext, ProjectSnapshot, PROTOCOL_VERSION,
};
use oxitone_oxp_builtin::SELECTED_PLUGIN_ID;

pub(super) struct TestTonePlugin(PluginDescriptor);

impl TestTonePlugin {
    pub(super) fn new() -> Self {
        Self(PluginDescriptor {
            plugin_id: "test.parity.tone".into(),
            plugin_version: "1.0.0".into(),
            kind: oxitone::PluginKind::Instrument,
            input_layout: ChannelLayout::None,
            output_layout: ChannelLayout::Stereo,
            parameters: vec![],
            capabilities: PluginCapabilities::default(),
            resources: vec![],
            state_schema: None,
            max_polyphony: Some(4),
        })
    }
}

impl Plugin for TestTonePlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        &self.0
    }
    fn create(&self, _host: &HostContext) -> Box<dyn PluginInstance> {
        struct Inst {
            sr: f64,
            phase: f64,
            active: bool,
        }
        impl PluginInstance for Inst {
            fn prepare(&mut self, sr: f64, _max_block: u32) {
                self.sr = sr;
            }
            fn process(&mut self, ctx: &mut ProcessContext<'_>) {
                for ev in ctx.note_events {
                    self.active = matches!(ev.kind, oxitone::NoteEventKind::NoteOn);
                }
                for f in 0..ctx.frames {
                    let s = if self.active {
                        (self.phase.sin() * 0.4) as f32
                    } else {
                        0.0
                    };
                    self.phase += std::f64::consts::TAU * 440.0 / self.sr.max(1.0);
                    ctx.outputs[0][f] = s;
                    ctx.outputs[1][f] = s;
                }
            }
            fn reset(&mut self) {
                self.phase = 0.0;
                self.active = false;
            }
            fn tail_frames(&self) -> u64 {
                0
            }
            fn latency_frames(&self) -> u64 {
                0
            }
        }
        Box::new(Inst {
            sr: 48_000.0,
            phase: 0.0,
            active: false,
        })
    }
}

pub(super) fn parity_snapshot(kind: &str) -> ProjectSnapshot {
    let beat = |n, d| Beat::new(n, d).unwrap();
    ProjectSnapshot {
        protocol_version: PROTOCOL_VERSION.to_string(),
        revision: 1,
        id: "prj_builtin_oxp_parity".into(),
        name: None,
        sample_rate: 48_000,
        block_size: 128,
        seed: 42,
        tempo_map: vec![TempoSegment {
            start_beat: Beat::ZERO,
            bpm: 124.0,
            curve: None,
        }],
        time_signature_map: vec![TimeSignatureSegment {
            start_bar: 1,
            numerator: 4,
            denominator: 4,
        }],
        markers: vec![],
        tracks: vec![TrackSpec {
            id: "trk_1".into(),
            name: None,
            channel_ids: vec!["chn_1".into()],
            tempo: None,
            pattern_clip_ids: vec!["pcl_1".into()],
            sample_clip_ids: vec![],
            enabled: None,
            mute: None,
            solo: None,
            midi_channel: None,
        }],
        patterns: vec![PatternSpec {
            id: "pat_1".into(),
            name: None,
            length_beats: beat(4, 1),
            notes: vec![
                NoteSpec {
                    id: None,
                    pitch: 60,
                    start: beat(0, 1),
                    duration: beat(1, 1),
                    velocity: 0.85,
                    off_velocity: None,
                    chance: None,
                    voice: None,
                    tags: None,
                    origin_key: None,
                },
                NoteSpec {
                    id: None,
                    pitch: 67,
                    start: beat(1, 1),
                    duration: beat(3, 2),
                    velocity: 0.75,
                    off_velocity: None,
                    chance: None,
                    voice: None,
                    tags: None,
                    origin_key: None,
                },
            ],
            parts: None,
        }],
        pattern_clips: vec![PatternClipSpec {
            id: "pcl_1".into(),
            pattern_id: "pat_1".into(),
            track_id: "trk_1".into(),
            start_beat: beat(0, 1),
            duration_beats: Some(beat(4, 1)),
            source_offset_beats: None,
            loop_count: None,
            last_beat: None,
            transpose: None,
            velocity_scale: None,
            probability: None,
            source_seed: None,
            enabled: None,
        }],
        sample_clips: vec![],
        samples: vec![],
        channels: vec![ChannelSpec {
            output_routes: None,
            midi_routes: None,
            id: "chn_1".into(),
            name: None,
            instrument: if kind == "instrument" {
                InstrumentRef {
                    instance_id: None,
                    plugin_id: SELECTED_PLUGIN_ID.into(),
                    plugin_version: "1.0.0".into(),
                    parameters: BTreeMap::new(),
                    resources: None,
                    state: None,
                }
            } else {
                InstrumentRef {
                    instance_id: None,
                    plugin_id: "test.parity.tone".into(),
                    plugin_version: "1.0.0".into(),
                    parameters: BTreeMap::new(),
                    resources: None,
                    state: None,
                }
            },
            effect_chain: if kind == "effect" {
                vec![EffectRef {
                    instance_id: None,
                    plugin_id: SELECTED_PLUGIN_ID.into(),
                    plugin_version: "1.0.0".into(),
                    parameters: BTreeMap::new(),
                    resources: None,
                    state: None,
                    bypass: None,
                    mix: None,
                }]
            } else {
                vec![]
            },
            level: 0.9,
            pan: -0.1,
            swing: None,
            mixer_channel_id: "mix_master".into(),
            mute: None,
            solo: None,
        }],
        mixer_channels: vec![],
        automation: vec![],
        automation_clips: None,
    }
}
