use crate::{ParameterEventInput, RenderGraph};
use oxitone_core::wire::{EffectRef, ProjectSnapshot};
use oxitone_graph::MASTER_MIXER_CHANNEL_ID;
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn inserts(effects: &[EffectRef]) -> Vec<Value> {
    effects
        .iter()
        .map(|effect| {
            json!({
                "instanceId": effect.instance_id,
                "pluginId": effect.plugin_id,
                "version": effect.plugin_version,
                "bypass": effect.bypass.unwrap_or(false),
                "mix": effect.mix.unwrap_or(1.),
                "parameters": effect.parameters
            })
        })
        .collect()
}

pub(super) fn catalog(
    project: &ProjectSnapshot,
    graph: &RenderGraph,
    controls: &[ParameterEventInput],
) -> Value {
    let markers = project
        .markers
        .iter()
        .map(|marker| {
            json!({
                "id": marker.id, "name": marker.name, "beat": marker.start_beat,
                "frame": graph.plan.tempo.beat_to_frame(marker.start_beat).to_string()
            })
        })
        .collect::<Vec<_>>();
    let channels=project.channels.iter().map(|channel|json!({
        "id": channel.id, "name": channel.name,
        "instrument": channel.instrument.plugin_id,
        "version": channel.instrument.plugin_version,
        "instanceId": channel.instrument.instance_id,
        "parameters": channel.instrument.parameters,
        "resources": channel.instrument.resources,
        "level": channel.level, "pan": channel.pan, "mute": channel.mute.unwrap_or(false),
        "mixerChannelId": channel.mixer_channel_id,
        "trackIds": graph.channel_tracks.get(&channel.id).map(Vec::as_slice).unwrap_or_default(),
        "outputRoutes": channel.output_routes, "midiRoutes": channel.midi_routes,
        "inserts": inserts(&channel.effect_chain)
    })).collect::<Vec<_>>();
    let buses=project.mixer_channels.iter().map(|bus|json!({
        "id": bus.id, "name": bus.name,
        "level": bus.level, "balance": bus.balance, "mute": bus.mute.unwrap_or(false),
        "masterSendRatio": (bus.id!=MASTER_MIXER_CHANNEL_ID).then(||bus.master_send_ratio.unwrap_or(1.)),
        "sends": bus.sends, "insertRoutes": bus.insert_routes, "inserts": inserts(&bus.inserts)
    })).collect::<Vec<_>>();
    let tracks=project.tracks.iter().map(|track|json!({
        "id": track.id, "name": track.name, "channelIds": track.channel_ids,
        "enabled": track.enabled.unwrap_or(true), "mute": track.mute.unwrap_or(false), "tempo": track.tempo
    })).collect::<Vec<_>>();
    let source_clips: BTreeMap<_, _> = project
        .sample_clips
        .iter()
        .map(|clip| (&clip.id, clip))
        .collect();
    let clips = graph
        .plan
        .sample_clips
        .iter()
        .map(|clip| {
            let src = source_clips[&clip.id];
            json!({
                "id": clip.id, "trackId": src.track_id, "sampleId": src.sample_id,
                "startFrame": clip.start_frame.to_string(), "endFrame": clip.end_frame.to_string(),
                "enabled": clip.enabled, "tempoSync": clip.tempo_sync, "loop": src.loop_spec,
                "rate": clip.rate, "gain": clip.gain, "pan": clip.pan
            })
        })
        .collect::<Vec<_>>();
    let samples=project.samples.iter().map(|sample|json!({
        "id": sample.id, "sha256": sample.sha256, "edits": sample.edits,
        "frames": sample.frames.to_string(), "sampleRate": sample.sample_rate, "channels": sample.channels
    })).collect::<Vec<_>>();
    let host_events = controls
        .iter()
        .map(|e| {
            json!({
                "entityId": e.entity_id, "parameterId": e.parameter_id,
                "value": e.value, "atFrame": e.at_frame.map(|f|f.to_string())
            })
        })
        .collect::<Vec<_>>();
    json!({
        "formatVersion": 1,
        "eventSource": "scheduled instrument notes after swing; plugin-generated MIDI is not transcribed",
        "clock": "absolute render frames; signal latency is reported separately",
        "markers": markers, "authoredTempoMap": project.tempo_map, "timeSignatureMap": project.time_signature_map,
        "tracks": tracks, "channels": channels, "buses": buses, "sampleClips": clips, "samples": samples,
        "automation": project.automation, "automationClips": project.automation_clips, "hostParameterEvents": host_events
    })
}
