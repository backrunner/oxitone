//! Normalize [`RawFlpProject`] into format-agnostic [`ImportedProject`] IR with diagnostics.

use std::collections::BTreeMap;
use std::path::PathBuf;

use oxitone_core::{Beat, OxitoneError};

use super::automation::{map_curve_mode, resolve_link_target};
use super::event_ids::*;
use super::mixer::{
    fl_channel_pan_to_bipolar, fl_channel_volume_to_linear, fl_mixer_pan_to_bipolar,
    fl_mixer_volume_to_linear, fl_send_level_to_ratio,
};
use super::raw::RawFlpProject;
use super::to_ir_arrangement::{build_arrangement, build_patterns, select_arrangement};
use super::wrapper::parse_fruity_wrapper;
use crate::diagnostics::DiagnosticCollector;
use crate::ir::*;
use crate::options::ArrangementSelector;

pub fn raw_to_ir(
    raw: &RawFlpProject,
    arrangement_selector: Option<&ArrangementSelector>,
    embedded_assets: BTreeMap<String, Vec<u8>>,
    source_base_dir: Option<PathBuf>,
    diagnostics: &mut DiagnosticCollector,
) -> Result<ImportedProject, OxitoneError> {
    let bpm = normalize_bpm(raw.bpm, diagnostics);
    let time_signature = normalize_time_signature(raw, diagnostics);
    let steps_per_beat = raw.steps_per_beat.unwrap_or(4).max(1);
    let beats_per_bar = u64::from(time_signature.0) * 4 / u64::from(time_signature.1);
    let default_bar_beats = Beat::new(beats_per_bar.max(1) as i64, 1)?;

    if raw.slide_note_count > 0 {
        diagnostics.warn(
            "FLP_NOTE_SLIDE_SKIPPED",
            format!(
                "skipped/downgraded {} FL Studio slide or portamento note flag(s); Oxitone notes use standard MIDI pitch semantics",
                raw.slide_note_count
            ),
            None,
        );
    }
    if raw.per_note_mod_count > 0 {
        diagnostics.info(
            "FLP_NOTE_MOD_SKIPPED",
            format!(
                "{} note(s) had non-default FL per-note pan/fine-pitch/ModX/ModY attributes not represented on Oxitone NoteSpec",
                raw.per_note_mod_count
            ),
            None,
        );
    }

    let channels = build_channels(raw);
    let mixer_buses = build_mixer_buses(raw);
    let patterns = build_patterns(raw, steps_per_beat, default_bar_beats, diagnostics)?;
    let automation_lanes = build_automation_lanes(raw, diagnostics)?;
    let selected_arr = select_arrangement(raw, arrangement_selector, diagnostics);
    let (tracks, markers) = match selected_arr {
        Some(arr) => build_arrangement(arr, raw, default_bar_beats, diagnostics)?,
        None => (Vec::new(), Vec::new()),
    };

    Ok(ImportedProject {
        source_format: "flp".to_string(),
        source_version: raw.version.clone(),
        name: raw.title.clone(),
        bpm,
        time_signature,
        sample_rate: 48_000,
        seed: 1,
        markers,
        mixer_buses,
        channels,
        patterns,
        tracks,
        automation_lanes,
        embedded_assets,
        source_base_dir,
    })
}

fn normalize_bpm(bpm: f64, diagnostics: &mut DiagnosticCollector) -> f64 {
    if !bpm.is_finite() || !(20.0..=999.0).contains(&bpm) {
        let clamped = if bpm.is_finite() {
            bpm.clamp(20.0, 999.0)
        } else {
            130.0
        };
        diagnostics.warn(
            "FLP_TEMPO_CLAMPED",
            format!("clamped source BPM {bpm} to Oxitone valid range 20..999 ({clamped})"),
            Some("tempo".to_string()),
        );
        return clamped;
    }
    bpm
}

fn normalize_time_signature(
    raw: &RawFlpProject,
    diagnostics: &mut DiagnosticCollector,
) -> (u32, u32) {
    let (num, den) = match (raw.time_sig_num, raw.time_sig_den) {
        (Some(n), Some(d)) if n > 0 && d > 0 => (u32::from(n), u32::from(d)),
        _ => (u32::from(raw.bar_steps.unwrap_or(4).max(1)), 4),
    };
    if matches!(den, 1 | 2 | 4 | 8 | 16) && (1..=32).contains(&num) {
        (num, den)
    } else {
        diagnostics.warn(
            "FLP_TIME_SIG_UNSUPPORTED",
            format!("unsupported FL time signature {num}/{den}; defaulting to 4/4"),
            Some("timeSignature".to_string()),
        );
        (4, 4)
    }
}

fn build_channels(raw: &RawFlpProject) -> Vec<ImportedChannel> {
    raw.channels
        .values()
        .map(|ch| {
            let kind = match ch.chan_type {
                CHAN_TYPE_AUDIO_CLIP => ImportedChannelKind::AudioClip,
                CHAN_TYPE_AUTOMATION => ImportedChannelKind::Automation,
                CHAN_TYPE_LAYER => ImportedChannelKind::Layer,
                CHAN_TYPE_GENERATOR | CHAN_TYPE_HYBRID => ImportedChannelKind::Synth,
                _ => {
                    if ch.sample_path.is_some() {
                        ImportedChannelKind::Sampler
                    } else if ch.plugin_name.is_some() {
                        ImportedChannelKind::Synth
                    } else {
                        ImportedChannelKind::Sampler
                    }
                }
            };
            let external_plugin =
                extract_external_plugin(ch.plugin_name.as_deref(), ch.plugin_state.as_deref());
            ImportedChannel {
                source_index: ch.index,
                name: ch.resolved_name(),
                kind,
                plugin_name: ch.plugin_name.clone(),
                raw_plugin_state: ch.plugin_state.clone(),
                external_plugin,
                sample_path: ch.sample_path.clone(),
                root_key: ch.root_key.min(127),
                level: fl_channel_volume_to_linear(ch.raw_volume),
                pan: fl_channel_pan_to_bipolar(ch.raw_pan),
                mute: !ch.enabled,
                mixer_bus_index: ch.mixer_insert,
            }
        })
        .collect()
}

fn build_mixer_buses(raw: &RawFlpProject) -> Vec<ImportedMixerBus> {
    raw.mixer_inserts
        .values()
        .map(|ins| {
            let sends = ins
                .routed_to
                .iter()
                .map(|&dest| {
                    let raw_send = ins.send_levels.get(&dest).copied().unwrap_or(12_800);
                    let sidechain = dest != 0 && raw_send == 0;
                    ImportedSend {
                        target_bus_index: dest,
                        ratio: fl_send_level_to_ratio(raw_send),
                        sidechain,
                        pre_fader: false,
                    }
                })
                .collect();
            let fx_slots = ins
                .fx_slots
                .iter()
                .map(|fx| {
                    let external_plugin = extract_external_plugin(
                        Some(fx.plugin_name.as_str()),
                        fx.plugin_state.as_deref(),
                    );
                    ImportedEffectSlot {
                        slot_index: fx.slot_index,
                        plugin_name: fx.plugin_name.clone(),
                        display_name: fx.display_name.clone(),
                        raw_state: fx.plugin_state.clone(),
                        external_plugin,
                        mix: fx.mix.clamp(0.0, 1.0),
                        bypass: fx.bypass,
                    }
                })
                .collect();
            ImportedMixerBus {
                source_index: ins.index,
                name: ins.name.clone(),
                level: fl_mixer_volume_to_linear(ins.raw_volume),
                balance: fl_mixer_pan_to_bipolar(ins.raw_pan),
                mute: ins.mute,
                solo: ins.solo,
                has_explicit_routing: ins.has_explicit_routing,
                sends,
                fx_slots,
            }
        })
        .collect()
}

fn extract_external_plugin(
    plugin_name: Option<&str>,
    state: Option<&[u8]>,
) -> Option<ImportedExternalPlugin> {
    let is_wrapper = plugin_name.is_some_and(|n| n.eq_ignore_ascii_case("Fruity Wrapper"));
    if !is_wrapper {
        return None;
    }
    parse_fruity_wrapper(state?)
}

fn build_automation_lanes(
    raw: &RawFlpProject,
    diagnostics: &mut DiagnosticCollector,
) -> Result<Vec<ImportedAutomationLane>, OxitoneError> {
    let mut lanes = Vec::new();
    for (&ch_idx, data) in &raw.automation_clips {
        let name = raw
            .channels
            .get(&ch_idx)
            .map(|c| c.resolved_name())
            .unwrap_or_else(|| format!("Automation {}", ch_idx + 1));
        let target = raw
            .automation_links
            .iter()
            .find(|l| l.channel_index == ch_idx)
            .map(resolve_link_target)
            .unwrap_or_else(|| {
                ImportedAutomationTarget::Unresolved(format!("channel[{ch_idx}] (unlinked)"))
            });
        let mut points = Vec::with_capacity(data.points.len());
        let mut approx_count = 0usize;
        let last_idx = data.points.len().saturating_sub(1);
        for (idx, pt) in data.points.iter().enumerate() {
            // FL Studio marks the final envelope node with `mode == 2` as a terminal marker;
            // keep non-terminal segments faithfully mapped and treat the terminal node as linear.
            let mode_byte = if idx == last_idx && pt.mode == 2 {
                0
            } else {
                pt.mode
            };
            let (mode, approx) = map_curve_mode(mode_byte, pt.tension);
            if approx {
                approx_count += 1;
            }
            points.push(ImportedAutomationPoint {
                beat: Beat::from_f64(pt.beat_offset.max(0.0))?,
                value: pt.value.clamp(0.0, 1.0),
                mode,
            });
        }
        if approx_count > 0 {
            diagnostics.info(
                "FLP_AUTOMATION_APPROXIMATED",
                format!(
                    "automation clip {name:?} contained {approx_count} specialized FL curve segment(s) approximated cleanly"
                ),
                Some(format!("channels[{ch_idx}]")),
            );
        }
        lanes.push(ImportedAutomationLane {
            source_channel_index: ch_idx,
            name,
            target,
            points,
            min_value: data.min_value,
            max_value: data.max_value,
        });
    }
    Ok(lanes)
}
