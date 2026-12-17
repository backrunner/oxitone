//! Dual-track plugin mapper: native DAW stock plugins -> Oxitone OXP, third-party VST3 ->
//! local `oxitone/vst3` passthrough (when installed) with portable OXP fallback.

mod fl_effect_decoders;
pub mod fl_effects;
mod fl_instrument_decoders;
pub mod fl_instruments;
pub mod vst3_resolve;

use oxitone_core::wire::{EffectRef, InstrumentRef};

use self::fl_effects::{map_fl_effect_slot, FlEffectMapping};
use self::fl_instruments::{map_fl_instrument, InstrumentMappingFidelity};
use self::vst3_resolve::{resolve_local_vst3, MappedVst3Binding};
use crate::diagnostics::DiagnosticCollector;
use crate::ir::{ImportedChannel, ImportedEffectSlot};
use crate::options::ImportOptions;

/// Result of mapping a synth channel: portable OXP instrument + optional local VST3 passthrough.
#[derive(Debug, Clone)]
pub struct MappedInstrumentResult {
    pub portable_instrument: InstrumentRef,
    pub vst3_binding: Option<MappedVst3Binding>,
    pub comment: Option<String>,
}

/// One ordered mixer insert slot as emitted into editable TypeScript (`src/mix.ts`).
#[derive(Debug, Clone)]
pub enum TsMixerInsert {
    Portable(EffectRef),
    Vst3 {
        binding: MappedVst3Binding,
        mix: Option<f64>,
        bypass: Option<bool>,
    },
}

/// Result of mapping a mixer FX slot: portable OXP inserts + optional local VST3 passthrough.
#[derive(Debug, Clone)]
pub struct MappedEffectSlotResult {
    pub portable_effects: Vec<EffectRef>,
    pub vst3_binding: Option<MappedVst3Binding>,
    pub unmapped_note: Option<ImportedEffectSlot>,
}

/// Map a synth/generator channel via the dual-track OXP + VST3 passthrough pipeline.
pub fn map_synth_channel(
    ch: &ImportedChannel,
    options: &ImportOptions,
    diagnostics: &mut DiagnosticCollector,
) -> MappedInstrumentResult {
    let loc = Some(format!("channels[{}]", ch.source_index));
    let mapped = map_fl_instrument(ch);

    if let Some(ext) = ch.external_plugin.as_ref() {
        let slug = format!(
            "ch_{:03}_{}",
            ch.source_index,
            ext.name.as_deref().unwrap_or("vst3")
        );
        if let Some(binding) = resolve_local_vst3(
            ext,
            options.plugin_mode,
            options.output_format,
            &options.vst3_search_dirs,
            &options.output_dir,
            &slug,
        ) {
            diagnostics.info(
                "IMPORT_VST3_PASSTHROUGH",
                format!(
                    "channel {:?} VST3 {:?} ({}) resolved locally at {}; TS output wires oxitone/vst3 passthrough",
                    ch.name, binding.display_name, binding.class_id, binding.bundle_path
                ),
                loc,
            );
            return MappedInstrumentResult {
                portable_instrument: mapped.instrument,
                vst3_binding: Some(binding),
                comment: Some(format!(
                    "VST3 passthrough for {:?} (portable snapshot uses OXP fallback)",
                    ext.name.as_deref().unwrap_or("VST3")
                )),
            };
        }

        let ext_label = ext
            .name
            .as_deref()
            .or(ch.plugin_name.as_deref())
            .unwrap_or("External Plugin");
        diagnostics.warn(
            "IMPORT_VST3_FALLBACK",
            format!(
                "channel {:?} wrapped plugin {:?} ({:?}{}) not available locally; mapped to portable OXP {}",
                ch.name,
                ext_label,
                ext.format,
                ext.vst3_class_id
                    .as_deref()
                    .map(|id| format!(", classId={id}"))
                    .unwrap_or_default(),
                mapped.instrument.plugin_id
            ),
            loc,
        );
        return MappedInstrumentResult {
            portable_instrument: mapped.instrument,
            vst3_binding: None,
            comment: Some(mapped.comment),
        };
    }

    let (code, is_warn, verb) = match mapped.fidelity {
        InstrumentMappingFidelity::Exact => ("IMPORT_INSTRUMENT_MAPPED", false, "mapped to"),
        InstrumentMappingFidelity::Approximated => {
            ("IMPORT_PLUGIN_APPROXIMATED", false, "approximated on")
        }
        InstrumentMappingFidelity::Placeholder => (
            "IMPORT_INSTRUMENT_PLACEHOLDER",
            true,
            "mapped to placeholder",
        ),
    };
    let msg = format!(
        "channel {:?} instrument {:?} {verb} {}",
        ch.name,
        ch.plugin_name.as_deref().unwrap_or("Generator"),
        mapped.instrument.plugin_id
    );
    if is_warn {
        diagnostics.warn(code, msg, loc);
    } else {
        diagnostics.info(code, msg, loc);
    }

    MappedInstrumentResult {
        portable_instrument: mapped.instrument,
        vst3_binding: None,
        comment: Some(mapped.comment),
    }
}

/// Map a mixer FX slot via the dual-track OXP + VST3 passthrough pipeline.
pub fn map_mixer_effect_slot(
    bus_idx: usize,
    bus_id: &str,
    slot: &ImportedEffectSlot,
    options: &ImportOptions,
    diagnostics: &mut DiagnosticCollector,
) -> MappedEffectSlotResult {
    let loc = Some(format!("mixer[{bus_idx}].inserts[{}]", slot.slot_index));
    let mapped = map_fl_effect_slot(slot);

    if let Some(ext) = slot.external_plugin.as_ref() {
        let slug = format!(
            "mix_{bus_idx:03}_slot_{}_{}",
            slot.slot_index,
            ext.name.as_deref().unwrap_or("vst3")
        );
        if let Some(binding) = resolve_local_vst3(
            ext,
            options.plugin_mode,
            options.output_format,
            &options.vst3_search_dirs,
            &options.output_dir,
            &slug,
        ) {
            diagnostics.info(
                "IMPORT_VST3_PASSTHROUGH",
                format!(
                    "mixer bus {bus_id} slot {} VST3 {:?} ({}) resolved locally at {}",
                    slot.slot_index, binding.display_name, binding.class_id, binding.bundle_path
                ),
                loc,
            );
            let portable = match mapped {
                FlEffectMapping::Exact(v) | FlEffectMapping::Approximated(v) => v,
                FlEffectMapping::IgnoredNonAudio | FlEffectMapping::Unmapped => Vec::new(),
            };
            return MappedEffectSlotResult {
                portable_effects: portable,
                vst3_binding: Some(binding),
                unmapped_note: None,
            };
        }

        let ext_label = ext
            .name
            .as_deref()
            .or(slot.display_name.as_deref())
            .unwrap_or(&slot.plugin_name);
        match mapped {
            FlEffectMapping::Exact(effects) | FlEffectMapping::Approximated(effects) => {
                diagnostics.warn(
                    "IMPORT_VST3_FALLBACK",
                    format!(
                        "mixer bus {bus_id} slot {} wrapped plugin {:?} ({:?}) mapped to portable OXP {}",
                        slot.slot_index,
                        ext_label,
                        ext.format,
                        effects
                            .first()
                            .map_or("oxitone.eq", |e| e.plugin_id.as_str())
                    ),
                    loc,
                );
                return MappedEffectSlotResult {
                    portable_effects: effects,
                    vst3_binding: None,
                    unmapped_note: None,
                };
            }
            FlEffectMapping::IgnoredNonAudio | FlEffectMapping::Unmapped => {
                diagnostics.warn(
                    "IMPORT_EFFECT_UNMAPPED",
                    format!(
                        "mixer bus {bus_id} slot {} wrapped plugin {:?} ({:?}) could not be resolved locally or approximated",
                        slot.slot_index, ext_label, ext.format
                    ),
                    loc,
                );
                return MappedEffectSlotResult {
                    portable_effects: Vec::new(),
                    vst3_binding: None,
                    unmapped_note: Some(slot.clone()),
                };
            }
        }
    }

    let (portable_effects, unmapped_note) = match mapped {
        FlEffectMapping::Exact(effects) => {
            let pid = effects.first().map_or("oxitone", |e| e.plugin_id.as_str());
            diagnostics.info(
                "IMPORT_EFFECT_MAPPED",
                format!(
                    "mixer bus {bus_id} slot {} {:?} mapped to {pid}",
                    slot.slot_index, slot.plugin_name
                ),
                loc,
            );
            (effects, None)
        }
        FlEffectMapping::Approximated(effects) => {
            let pid = effects.first().map_or("oxitone", |e| e.plugin_id.as_str());
            diagnostics.info(
                "IMPORT_PLUGIN_APPROXIMATED",
                format!(
                    "mixer bus {bus_id} slot {} {:?} approximated on {pid}",
                    slot.slot_index, slot.plugin_name
                ),
                loc,
            );
            (effects, None)
        }
        FlEffectMapping::IgnoredNonAudio => {
            diagnostics.info(
                "IMPORT_EFFECT_NON_AUDIO_SKIPPED",
                format!(
                    "mixer bus {bus_id} slot {} non-audio utility plugin {:?} skipped",
                    slot.slot_index, slot.plugin_name
                ),
                loc,
            );
            (Vec::new(), None)
        }
        FlEffectMapping::Unmapped => {
            diagnostics.warn(
                "IMPORT_EFFECT_UNMAPPED",
                format!(
                    "mixer bus {bus_id} slot {} plugin {:?} is not mapped (preserved as comment)",
                    slot.slot_index, slot.plugin_name
                ),
                loc,
            );
            (Vec::new(), Some(slot.clone()))
        }
    };
    MappedEffectSlotResult {
        portable_effects,
        vst3_binding: None,
        unmapped_note,
    }
}
