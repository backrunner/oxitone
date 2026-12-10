//! First-party Slicer (`oxitone.slicer`) on the unified Plugin ABI 1.0 contract.
//! Resolves slices, sample lookup, and `tempoSync: "repitch"` entirely via ABI 1.0
//! `HostCallbacks` and per-block `TransportInfo` — zero host-specific backdoors.

mod instance;
mod onset;
mod params;
mod resolve;
mod state;
mod validate;

#[cfg(test)]
#[path = "../../tests/unit/slicer/tests.rs"]
mod tests;

use std::sync::OnceLock;

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::ParameterSpec;
use oxitone_core::Beat;
use oxitone_graph::abi::{
    ConfigValidationContext, CreateContext, HostContext, Plugin, PluginInstance,
};
use oxitone_graph::descriptor::PluginDescriptor;

pub use instance::SlicerInstance;
pub use onset::{detect_onsets_v1, ONSET_ALGORITHM_V1};
pub use resolve::resolve_slices;
pub use state::{parse_state, PlayMode, ResolvedSlice, SlicerConfig, MAX_SLICES};

static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();

pub fn descriptor() -> &'static PluginDescriptor {
    oxitone_graph::cached_descriptor(&DESCRIPTOR, params::descriptor)
}

pub fn parameter_specs() -> &'static [ParameterSpec] {
    &descriptor().parameters
}

pub struct SlicerPlugin;

impl Plugin for SlicerPlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        descriptor()
    }

    fn validate_config(&self, ctx: &ConfigValidationContext<'_>) -> Result<(), OxitoneError> {
        let Some(state) = ctx.state else {
            return Ok(());
        };
        if ctx.parameters.contains_key("tempoFactor") {
            return Err(OxitoneError::with_path(
                codes::INVALID_PROJECT,
                "tempoFactor is reserved for the host; use state.tempoSync",
                ctx.path,
            ));
        }
        validate::check_slicer_state(ctx.path, state, ctx.sample_frames)
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        let values: Vec<f64> = parameter_specs().iter().map(|s| s.default).collect();
        Box::new(SlicerInstance::new(
            host.sample_rate,
            host.max_block_size as usize,
            values,
            None,
            Vec::new(),
            60,
            PlayMode::Oneshot,
        ))
    }

    fn try_create_v3(
        &self,
        ctx: &CreateContext<'_>,
    ) -> Result<Box<dyn PluginInstance>, OxitoneError> {
        if !ctx.resources.is_empty() {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                "oxitone.slicer takes its sample via state.sampleId, not resources",
            ));
        }
        let state = ctx.state.ok_or_else(|| {
            OxitoneError::with_path(
                codes::INVALID_PROJECT,
                "oxitone.slicer requires InstrumentRef.state (the slice table)",
                "$.state",
            )
        })?;
        let values = crate::params::initial_values(parameter_specs(), ctx.parameters)?;
        let parsed = parse_state(state)?;
        let sample = ctx
            .callbacks
            .and_then(|cb| cb.resolve_sample(&parsed.sample_id))
            .ok_or_else(|| {
                OxitoneError::with_path(
                    codes::ASSET_UNAVAILABLE,
                    format!("sample {:?} is not prepared", parsed.sample_id),
                    "$.state.sampleId",
                )
            })?;
        let bpm0 = ctx
            .callbacks
            .and_then(|cb| cb.bpm_at_frame(0))
            .unwrap_or(120.0)
            .max(1e-9);
        let sample_frames = sample.frames();
        let sample_musical = sample.musical_length_beats;
        let sample_rate = ctx.host.sample_rate;
        let has_tempo_cb = ctx.callbacks.and_then(|cb| cb.bpm_at_frame(0)).is_some();
        let beat_to_frame = |beat: Beat| -> Option<u64> {
            let b = beat.to_f64();
            if let Some(musical) = sample_musical {
                Some(((b / musical.to_f64().max(1e-9)) * sample_frames as f64).round() as u64)
            } else if has_tempo_cb {
                Some(((b * 60.0 / bpm0) * sample_rate).round() as u64)
            } else {
                None
            }
        };
        let beat_cb: Option<&dyn Fn(Beat) -> Option<u64>> =
            if sample_musical.is_some() || has_tempo_cb {
                Some(&beat_to_frame)
            } else {
                None
            };
        let slices = resolve_slices(&parsed, &sample, beat_cb)?;

        let repitch_factor_per_bpm = if state.get("tempoSync").and_then(|v| v.as_str())
            == Some("repitch")
        {
            let seconds = sample.channels[0].len() as f64 / f64::from(sample.sample_rate);
            let native_bpm = sample_musical
                .map(|beats| beats.to_f64() * 60.0 / seconds)
                .unwrap_or(bpm0);
            let factor_per_bpm = native_bpm.recip();
            let (lo, hi) = ctx
                .callbacks
                .and_then(|cb| cb.tempo_range())
                .unwrap_or((bpm0, bpm0));
            if !factor_per_bpm.is_finite()
                || lo * factor_per_bpm < 0.25 - 1e-12
                || hi * factor_per_bpm > 4.0 + 1e-12
            {
                return Err(OxitoneError::with_path(
                        codes::INVALID_PROJECT,
                        "Slicer repitch tempo factor must stay within 0.25..=4; check musicalLengthBeats and tempo",
                        "$.instrument.state.tempoSync",
                    ));
            }
            Some(factor_per_bpm)
        } else {
            None
        };

        let mut instance = SlicerInstance::with_quality(
            ctx.resample_quality,
            ctx.host.sample_rate,
            ctx.host.max_block_size as usize,
            values,
            Some(sample),
            slices,
            parsed.trigger_note,
            parsed.play_mode,
        );
        instance.set_repitch_factor_per_bpm(repitch_factor_per_bpm);
        Ok(Box::new(instance))
    }
}
