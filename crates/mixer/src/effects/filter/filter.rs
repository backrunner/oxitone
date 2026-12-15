//! One or two cascaded TPT state-variable sections with continuous cutoff and Q.

use std::sync::OnceLock;

use super::state_variable::{Response, Stage};
use crate::effects::common::glide::Glide;
use oxitone_core::wire::{ParameterMapping, ParameterSmoothing, ParameterUnit};
use oxitone_dsp::biquad::BiquadKind;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};

use crate::effects::{descriptor, enum_param, param};

pub struct FilterPlugin;

static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();

impl Plugin for FilterPlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        oxitone_graph::cached_descriptor(&DESCRIPTOR, || {
            descriptor(
                "oxitone.filter",
                vec![
                    enum_param(
                        "mode",
                        "Mode (0=lp 1=hp 2=bp 3=notch 4=allpass)",
                        0.0,
                        4.0,
                        0.0,
                    ),
                    enum_param("slope", "Slope (0=12dB 1=24dB)", 0.0, 1.0, 0.0),
                    param(
                        "cutoffHz",
                        "Cutoff",
                        ParameterUnit::Hz,
                        20.0,
                        20_000.0,
                        1000.0,
                        ParameterSmoothing::OnePole,
                        ParameterMapping::Log,
                    ),
                    param(
                        "resonance",
                        "Resonance (Q)",
                        ParameterUnit::Normalized,
                        0.1,
                        24.0,
                        0.707,
                        ParameterSmoothing::Linear,
                        ParameterMapping::Log,
                    ),
                ],
                PluginCapabilities::default(),
            )
        })
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(FilterInstance::new(host.sample_rate))
    }

    fn try_create_configured(
        &self,
        host: &HostContext,
        parameters: &std::collections::BTreeMap<String, f64>,
        state: Option<&serde_json::Value>,
    ) -> Result<Box<dyn PluginInstance>, oxitone_core::OxitoneError> {
        crate::effects::reject_state(state)?;
        let mut instance = FilterInstance::new(host.sample_rate);
        for (id, &val) in parameters {
            instance.set_parameter(id, val);
        }
        Ok(Box::new(instance))
    }
}

struct FilterInstance {
    sample_rate: f64,
    kind: BiquadKind,
    cascade: bool,
    cutoff: Glide,
    q: Glide,
    stages: [[Stage; 2]; 2],
    response: Response,
    first: bool,
    dirty: bool,
}

impl FilterInstance {
    fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            kind: BiquadKind::Lowpass,
            cascade: false,
            cutoff: Glide::new(1000., sample_rate, 15.),
            q: Glide::new(0.707, sample_rate, 5.),
            stages: Default::default(),
            response: Response::default(),
            first: true,
            dirty: true,
        }
    }

    fn set_parameter(&mut self, id: &str, value: f64) {
        if !value.is_finite() {
            return;
        }
        match id {
            "mode" => {
                self.kind = match value.round().clamp(0., 4.) as u8 {
                    1 => BiquadKind::Highpass,
                    2 => BiquadKind::Bandpass,
                    3 => BiquadKind::Notch,
                    4 => BiquadKind::Allpass,
                    _ => BiquadKind::Lowpass,
                }
            }
            "slope" => {
                self.cascade = value.round() >= 1.;
                if !self.cascade {
                    self.stages[1] = Default::default();
                }
            }
            "cutoffHz" => self.cutoff.set(value.clamp(20., 20000.)),
            "resonance" => self.q.set(value.clamp(0.1, 24.)),
            _ => {}
        }
    }

    fn redesign(&mut self) {
        self.dirty = false;
        self.response = Response::new(
            self.kind,
            self.sample_rate,
            self.cutoff.next(),
            self.q.next(),
            0.,
        );
    }
}

impl PluginInstance for FilterInstance {
    fn initial_parameters_applied(&self) -> bool {
        true
    }

    fn prepare(&mut self, sample_rate: f64, _: u32) {
        self.sample_rate = sample_rate;
        self.cutoff = Glide::new(self.cutoff.target(), sample_rate, 15.);
        self.q = Glide::new(self.q.target(), sample_rate, 5.);
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        let previous = self.kind;
        for event in ctx.parameter_events {
            self.set_parameter(event.parameter_id, event.value);
        }
        self.dirty |= previous != self.kind;
        if self.first && ctx.frames > 0 {
            self.cutoff.reset();
            self.q.reset();
            self.first = false;
            self.redesign();
        }
        for n in 0..ctx.frames {
            if self.dirty || self.cutoff.moving() || self.q.moving() {
                self.redesign();
            }
            for ch in 0..2 {
                let y = self.stages[0][ch].next(ctx.inputs[ch][n], &self.response);
                ctx.outputs[ch][n] = if self.cascade {
                    self.stages[1][ch].next(y, &self.response)
                } else {
                    y
                };
            }
        }
    }

    fn reset(&mut self) {
        self.stages = Default::default();
        self.first = true;
    }

    fn tail_frames(&self) -> u64 {
        0
    }
    fn latency_frames(&self) -> u64 {
        0
    }
}
