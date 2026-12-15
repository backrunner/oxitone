//! Four-times-oversampled distortion, independent input/output smoothing and DC rejection.
use crate::effects::{db_to_linear, descriptor, enum_param, oversample::Oversampler4x, param};
use oxitone_core::wire::{
    ParameterMapping as Map, ParameterSmoothing as Smooth, ParameterUnit as Unit,
};
use oxitone_dsp::{
    ftz::{flush_denormal, flush_denormal_f64},
    gain_pan::OnePoleSmoother,
};
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;

pub struct DistortionPlugin;
impl Plugin for DistortionPlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        static DESC: OnceLock<PluginDescriptor> = OnceLock::new();
        oxitone_graph::cached_descriptor(&DESC, || {
            descriptor(
                "oxitone.distortion",
                vec![
                    enum_param("mode", "Mode (soft/hard/fold/asymmetric)", 0., 3., 0.),
                    param(
                        "driveDb",
                        "Drive",
                        Unit::Db,
                        0.,
                        36.,
                        6.,
                        Smooth::OnePole,
                        Map::Linear,
                    ),
                    param(
                        "outputDb",
                        "Output",
                        Unit::Db,
                        -36.,
                        12.,
                        -6.,
                        Smooth::OnePole,
                        Map::Linear,
                    ),
                    param(
                        "toneHz",
                        "Tone",
                        Unit::Hz,
                        200.,
                        20000.,
                        16000.,
                        Smooth::None,
                        Map::Log,
                    ),
                    param(
                        "bias",
                        "Asymmetry",
                        Unit::Normalized,
                        -1.,
                        1.,
                        0.2,
                        Smooth::None,
                        Map::Bipolar,
                    ),
                ],
                PluginCapabilities::default(),
            )
        })
    }
    fn try_create_v3(
        &self,
        ctx: &oxitone_graph::CreateContext<'_>,
    ) -> Result<Box<dyn PluginInstance>, oxitone_core::OxitoneError> {
        super::validate_gain_config(ctx)?;
        let mut instance = Instance::new(ctx.host.sample_rate, ctx.host.max_block_size);
        for (key, value) in ctx.parameters {
            instance.parameter(key, *value);
        }
        instance.reset();
        Ok(Box::new(instance))
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(Instance::new(host.sample_rate, host.max_block_size))
    }
}
struct Instance {
    rate: f64,
    mode: usize,
    bias: f32,
    tone: f64,
    drive_db: f64,
    out_db: f64,
    drive: OnePoleSmoother,
    output: OnePoleSmoother,
    os: [Oversampler4x; 2],
    gains: Vec<f32>,
    out_gains: Vec<f32>,
    max_block: usize,
    dc: [f64; 2],
    low: [f32; 2],
}
impl Instance {
    fn new(rate: f64, block: u32) -> Self {
        let max_block = (block as usize).max(1);
        let mut drive = OnePoleSmoother::new(rate, 5.);
        drive.snap(db_to_linear(6.));
        let mut output = OnePoleSmoother::new(rate, 5.);
        output.snap(db_to_linear(-6.));
        Self {
            rate,
            mode: 0,
            bias: 0.2,
            tone: 16000.,
            drive_db: 6.,
            out_db: -6.,
            drive,
            output,
            os: std::array::from_fn(|_| Oversampler4x::new(max_block)),
            gains: vec![0.; max_block],
            out_gains: vec![0.; max_block],
            max_block,
            dc: [0.; 2],
            low: [0.; 2],
        }
    }
    fn parameter(&mut self, id: &str, value: f64) {
        if !value.is_finite() {
            return;
        }
        match id {
            "mode" => self.mode = value.round().clamp(0., 3.) as usize,
            "bias" => self.bias = value.clamp(-1., 1.) as f32,
            "toneHz" => self.tone = value.clamp(200., 20000.),
            "driveDb" => {
                self.drive_db = value.clamp(0., 36.);
                self.drive.set_target(db_to_linear(self.drive_db));
            }
            "outputDb" => {
                self.out_db = value.clamp(-36., 12.);
                self.output.set_target(db_to_linear(self.out_db));
            }
            _ => {}
        }
    }
}
impl PluginInstance for Instance {
    fn initial_parameters_applied(&self) -> bool {
        true
    }

    fn prepare(&mut self, rate: f64, block: u32) {
        let max_block = (block as usize).max(1);
        self.rate = rate;
        self.drive = OnePoleSmoother::new(rate, 5.);
        self.output = OnePoleSmoother::new(rate, 5.);
        self.os = std::array::from_fn(|_| Oversampler4x::new(max_block));
        self.gains = vec![0.; max_block];
        self.out_gains = vec![0.; max_block];
        self.max_block = max_block;
        self.reset();
    }
    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        for event in ctx.parameter_events {
            self.parameter(event.parameter_id, event.value);
        }
        let mode = self.mode;
        let bias = self.bias;
        let bias_tanh = bias.tanh();
        let tone = (1. - (-std::f64::consts::TAU * self.tone / self.rate).exp()) as f32;
        let dc = 1. - (-std::f64::consts::TAU * 8. / self.rate).exp();
        crate::effects::pass_inputs(ctx);
        let mut offset = 0;
        while offset < ctx.frames {
            let chunk = (ctx.frames - offset).min(self.max_block);
            let drive_settled = self.drive.is_settled();
            let out_settled = self.output.is_settled();
            let drive_const = self.drive.value();
            let out_const = self.output.value();
            if !drive_settled {
                for n in 0..chunk {
                    self.gains[n] = self.drive.next_sample();
                }
            }
            if !out_settled {
                for n in 0..chunk {
                    self.out_gains[n] = self.output.next_sample();
                }
            }
            let gains = &self.gains[..chunk];
            for ch in 0..2 {
                let wet = self.os[ch].process(
                    &ctx.outputs[ch][offset..offset + chunk],
                    true,
                    &mut |band| {
                        for (i, value) in band.iter_mut().enumerate() {
                            let g = if drive_settled {
                                drive_const
                            } else {
                                gains[i / 4]
                            };
                            let x = *value * g;
                            *value = match mode {
                                1 => x.clamp(-1., 1.),
                                2 => (x * std::f32::consts::FRAC_PI_2).sin(),
                                3 => (x + bias).tanh() - bias_tanh,
                                _ => x.tanh(),
                            };
                        }
                    },
                );
                for (n, &value) in wet.iter().enumerate() {
                    let v64 = f64::from(value);
                    self.dc[ch] = flush_denormal_f64(self.dc[ch] + (v64 - self.dc[ch]) * dc);
                    let clean = (v64 - self.dc[ch]) as f32;
                    self.low[ch] = flush_denormal(self.low[ch] + (clean - self.low[ch]) * tone);
                    let og = if out_settled {
                        out_const
                    } else {
                        self.out_gains[n]
                    };
                    ctx.outputs[ch][offset + n] = self.low[ch] * og;
                }
            }
            offset += chunk;
        }
    }
    fn reset(&mut self) {
        for os in &mut self.os {
            os.reset();
        }
        self.dc = [0.; 2];
        self.low = [0.; 2];
        self.drive.snap(db_to_linear(self.drive_db));
        self.output.snap(db_to_linear(self.out_db));
    }
    fn latency_frames(&self) -> u64 {
        crate::effects::oversample::LATENCY_4X as u64
    }
    fn tail_frames(&self) -> u64 {
        0
    }
}
