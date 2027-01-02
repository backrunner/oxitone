//! Imported channels as Oxitone Channels, with the IDs the rest of the mapping refers to.

use std::collections::BTreeMap;

use oxitone_core::wire::{ChannelSpec, InstrumentRef};

use super::mixer_graph::{MappedMixer, MASTER_ID};
use super::plugins::fl_instruments::{audio_carrier_instrument, placeholder_wavetable};
use super::plugins::map_synth_channel;
use super::plugins::vst3_resolve::MappedVst3Binding;
use super::samples::ImportedSampleTable;
use crate::diagnostics::DiagnosticCollector;
use crate::ir::{ImportedChannel, ImportedChannelKind, ImportedProject};
use crate::options::ImportOptions;

/// Root key of instruments that do not declare one.
const DEFAULT_ROOT_KEY: u8 = 60;

/// A channel that plays notes.
#[derive(Debug, Clone)]
pub struct PlayableChannel {
    pub id: String,
    /// Semitones to add to its notes, for a source root key its instrument cannot express.
    pub transpose: i16,
}

pub(super) struct MappedChannels {
    pub channels: Vec<ChannelSpec>,
    /// By source index.
    pub playable: BTreeMap<usize, PlayableChannel>,
    /// Source index -> ID, with the carriers of audio clips, so that sample clips and automation
    /// reach either.
    pub all_ids: BTreeMap<usize, String>,
    pub comments: BTreeMap<String, String>,
    pub vst3_bindings: BTreeMap<String, MappedVst3Binding>,
}

/// Semitones a channel's root key moves its notes by. The root of a recording is the pitch of that
/// recording, so it sounds as written: through `rootKey` in a sampler, and as it is in a stand-in.
fn root_transpose(ch: &ImportedChannel) -> i16 {
    let granulizer = ch
        .plugin_name
        .as_deref()
        .is_some_and(|name| name.eq_ignore_ascii_case("Fruity Granulizer"));
    if ch.kind == ImportedChannelKind::Sampler || granulizer {
        0
    } else {
        i16::from(DEFAULT_ROOT_KEY) - i16::from(ch.root_key)
    }
}

pub(super) fn map_channels(
    ir: &ImportedProject,
    samples: &ImportedSampleTable,
    mixer: &MappedMixer,
    options: &ImportOptions,
    diagnostics: &mut DiagnosticCollector,
) -> MappedChannels {
    let mut channels = Vec::new();
    let mut playable: BTreeMap<usize, PlayableChannel> = BTreeMap::new();
    let mut all_ids: BTreeMap<usize, String> = BTreeMap::new();
    let mut channel_comments: BTreeMap<String, String> = BTreeMap::new();
    let mut channel_vst3_bindings: BTreeMap<String, MappedVst3Binding> = BTreeMap::new();
    let mut next_ch = 1usize;

    for ch in &ir.channels {
        match ch.kind {
            ImportedChannelKind::Automation => continue,
            ImportedChannelKind::AudioClip => {
                // AudioClips play via SampleClip on the Playlist, but Oxitone's render graph only
                // routes SampleClip audio through Channels bound on `Track.channel_ids`. Create a
                // lightweight carrier Channel when the audio sample resolved so clips render through
                // their assigned Mixer bus and effects instead of being silenced.
                if !samples.channel_sample_ids.contains_key(&ch.source_index) {
                    continue;
                }
                let ch_id = format!("chn_{next_ch:04}");
                next_ch += 1;
                all_ids.insert(ch.source_index, ch_id.clone());
                let mixer_channel_id = mixer
                    .bus_ids
                    .get(&ch.mixer_bus_index)
                    .cloned()
                    .unwrap_or_else(|| MASTER_ID.to_string());
                channel_comments.insert(
                    ch_id.clone(),
                    format!("Audio clip carrier channel for {:?}", ch.name),
                );
                channels.push(ChannelSpec {
                    midi_routes: None,
                    id: ch_id,
                    name: Some(ch.name.clone()),
                    instrument: audio_carrier_instrument(),
                    effect_chain: Vec::new(),
                    level: 1.0,
                    pan: 0.0,
                    swing: None,
                    mixer_channel_id,
                    output_routes: None,
                    mute: if ch.mute { Some(true) } else { None },
                    solo: None,
                });
                continue;
            }
            ImportedChannelKind::Layer => {
                diagnostics.info(
                    "IMPORT_CHANNEL_LAYER_EXPANDED",
                    format!(
                        "channel {:?} is a Layer controller (notes expanded to child channels)",
                        ch.name
                    ),
                    Some(format!("channels[{}]", ch.source_index)),
                );
                if ch.root_key != DEFAULT_ROOT_KEY {
                    diagnostics.warn(
                        "IMPORT_LAYER_ROOT_NOTE_IGNORED",
                        format!(
                            "Layer {:?} has its own root note, which is not applied to its child channels",
                            ch.name
                        ),
                        Some(format!("channels[{}]", ch.source_index)),
                    );
                }
                continue;
            }
            ImportedChannelKind::Sampler | ImportedChannelKind::Synth => {}
        }

        let ch_id = format!("chn_{next_ch:04}");
        next_ch += 1;

        let mixer_channel_id = mixer
            .bus_ids
            .get(&ch.mixer_bus_index)
            .cloned()
            .unwrap_or_else(|| MASTER_ID.to_string());

        let instrument = if ch.kind == ImportedChannelKind::Sampler {
            if let Some(sample_id) = samples.channel_sample_ids.get(&ch.source_index) {
                let mut params = BTreeMap::new();
                if ch.root_key != DEFAULT_ROOT_KEY {
                    params.insert("rootKey".to_string(), f64::from(ch.root_key));
                }
                let mut resources = BTreeMap::new();
                resources.insert("sample".to_string(), sample_id.clone());
                InstrumentRef {
                    instance_id: None,
                    plugin_id: "oxitone.sampler".to_string(),
                    plugin_version: "1.0.0".to_string(),
                    parameters: params,
                    resources: Some(resources),
                    state: None,
                }
            } else {
                channel_comments.insert(
                    ch_id.clone(),
                    format!(
                        "Placeholder synth: missing sampler audio {:?}",
                        ch.sample_path.as_deref().unwrap_or("<none>")
                    ),
                );
                placeholder_wavetable()
            }
        } else {
            let mapped_inst = map_synth_channel(ch, options, diagnostics);
            if let Some(comment) = mapped_inst.comment {
                channel_comments.insert(ch_id.clone(), comment);
            }
            if let Some(vst3) = mapped_inst.vst3_binding {
                channel_vst3_bindings.insert(ch_id.clone(), vst3);
            }
            mapped_inst.portable_instrument
        };

        let transpose = root_transpose(ch);
        if transpose != 0 {
            diagnostics.info(
                "IMPORT_ROOT_NOTE_TRANSPOSED",
                format!(
                    "notes of channel {:?} are transposed by {transpose:+} semitones for its root note",
                    ch.name
                ),
                Some(format!("channels[{}]", ch.source_index)),
            );
        }
        let id = ch_id.clone();
        playable.insert(ch.source_index, PlayableChannel { id, transpose });

        channels.push(ChannelSpec {
            midi_routes: None,
            id: ch_id,
            name: Some(ch.name.clone()),
            instrument,
            effect_chain: Vec::new(),
            level: ch.level.clamp(0.0, 2.0),
            pan: ch.pan.clamp(-1.0, 1.0),
            swing: None,
            mixer_channel_id,
            output_routes: None,
            mute: if ch.mute { Some(true) } else { None },
            solo: None,
        });
    }

    all_ids.extend(
        playable
            .iter()
            .map(|(&index, channel)| (index, channel.id.clone())),
    );
    MappedChannels {
        channels,
        playable,
        all_ids,
        comments: channel_comments,
        vst3_bindings: channel_vst3_bindings,
    }
}
