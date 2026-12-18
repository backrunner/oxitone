//! Materialize only displayed sample envelopes from the graph's existing prepared data.
//! Runs on the control thread. No disk reads, decoding, or new plugin instances.
use crate::{engine::model::ViewProject, playlist::sample_waveform::SampleWaveform};
use oxitone_core::wire::{InstrumentRef, ProjectSnapshot};
use oxitone_render::SampleStore;
use std::{collections::HashMap, sync::Arc};

fn instrument_sample(instrument: &InstrumentRef) -> Option<&str> {
    if instrument.plugin_version != "1.0.0" {
        return None;
    }
    match instrument.plugin_id.as_str() {
        "oxitone.sampler" => instrument
            .resources
            .as_ref()?
            .get("sample")
            .map(String::as_str),
        "oxitone.slicer" => instrument.state.as_ref()?.get("sampleId")?.as_str(),
        _ => None,
    }
}

pub(super) fn collect(
    snapshot: &ProjectSnapshot,
    store: &SampleStore,
    previous: Option<&ViewProject>,
) -> HashMap<String, Arc<SampleWaveform>> {
    let clips = snapshot
        .sample_clips
        .iter()
        .map(|clip| clip.sample_id.as_str());
    let instruments = snapshot
        .channels
        .iter()
        .filter_map(|channel| instrument_sample(&channel.instrument));
    let impulses = snapshot
        .channels
        .iter()
        .flat_map(|ch| &ch.effect_chain)
        .chain(snapshot.mixer_channels.iter().flat_map(|bus| &bus.inserts))
        .filter(|effect| {
            effect.plugin_id == "oxitone.convolver" && effect.plugin_version == "1.0.0"
        })
        .filter_map(|effect| {
            effect
                .resources
                .as_ref()?
                .get("impulse")
                .map(String::as_str)
        });

    let mut result = HashMap::new();
    for id in clips.chain(instruments).chain(impulses) {
        if result.contains_key(id) {
            continue;
        }
        if let Some(sample) = store.get_prepared(id) {
            let existing = previous.and_then(|project| project.sample_waveforms.get(id));
            result.insert(id.to_owned(), SampleWaveform::project(&sample, existing));
        }
    }
    result
}
