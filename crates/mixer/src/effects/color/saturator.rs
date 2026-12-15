//! `oxitone.saturator` — tanh/cubic waveshaper with selectable 2x/4x
//! oversampling. The 4x cascade always runs (linear second stage in 2x
//! mode), so the reported latency (72 frames) never changes outside
//! `prepare`. Drive and output gain are smoothed per sample.

use std::sync::OnceLock;

use oxitone_core::wire::{ParameterMapping, ParameterSmoothing, ParameterUnit};
use oxitone_dsp::gain_pan::OnePoleSmoother;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};

use crate::effects::oversample::Oversampler4x;
use crate::effects::{db_to_linear, descriptor, enum_param, param};

pub struct SaturatorPlugin;

static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();

impl Plugin for SaturatorPlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        oxitone_graph::cached_descriptor(&DESCRIPTOR, || {
            descriptor(
                "oxitone.saturator",
                vec![
                    enum_param("curve", "Curve (0=tanh 1=cubic)", 0.0, 1.0, 0.0),
                    enum_param("oversample", "Oversample (0=2x 1=4x)", 0.0, 1.0, 1.0),
                    param(
                        "driveDb",
                        "Drive",
                        ParameterUnit::Db,
                        0.0,
                        36.0,
                        12.0,
                        ParameterSmoothing::OnePole,
                        ParameterMapping::Linear,
                    ),
                    param(
                        "outputDb",
                        "Output",
                        ParameterUnit::Db,
                        -24.0,
                        12.0,
                        0.0,
                        ParameterSmoothing::OnePole,
                        ParameterMapping::Linear,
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
        let mut instance = SaturatorInstance::new(ctx.host.sample_rate, ctx.host.max_block_size);
        for (key, value) in ctx.parameters {
            instance.set_parameter(key, *value);
        }
        instance.reset();
        Ok(Box::new(instance))
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(SaturatorInstance::new(
            host.sample_rate,
            host.max_block_size,
        ))
    }
}

fn shape(x: f32, curve: u8) -> f32 {
    if curve == 0 {
        x.tanh()
    } else if x.abs() <= 1.5 {
        x - x * x * x * (4.0 / 27.0)
    } else {
        x.signum()
    }
}

struct SaturatorInstance {
    curve: u8,
    at_4x: bool,
    drive_db: f64,
    output_db: f64,
    gain_smooth: OnePoleSmoother,
    out_smooth: OnePoleSmoother,
    os_left: Oversampler4x,
    os_right: Oversampler4x,
    drive_buf: Vec<f32>,
    out_buf: Vec<f32>,
    max_block: usize,
}

impl SaturatorInstance {
    fn new(sample_rate: f64, max_block_size: u32) -> Self {
        let max_block = (max_block_size as usize).max(1);
        let mut gain_smooth = OnePoleSmoother::new(sample_rate, 20.0);
        gain_smooth.snap(db_to_linear(12.0));
        let mut out_smooth = OnePoleSmoother::new(sample_rate, 20.0);
        out_smooth.snap(1.0);
        Self {
            curve: 0,
            at_4x: true,
            drive_db: 12.0,
            output_db: 0.0,
            gain_smooth,
            out_smooth,
            os_left: Oversampler4x::new(max_block),
            os_right: Oversampler4x::new(max_block),
            drive_buf: vec![db_to_linear(12.0); max_block],
            out_buf: vec![1.0; max_block],
            max_block,
        }
    }

    fn set_parameter(&mut self, id: &str, value: f64) {
        if !value.is_finite() {
            return;
        }
        match id {
            "curve" => self.curve = value.round().clamp(0.0, 1.0) as u8,
            "oversample" => self.at_4x = value.round() >= 1.0,
            "driveDb" => {
                self.drive_db = value.clamp(0.0, 36.0);
                self.gain_smooth.set_target(db_to_linear(self.drive_db));
            }
            "outputDb" => {
                self.output_db = value.clamp(-24.0, 12.0);
                self.out_smooth.set_target(db_to_linear(self.output_db));
            }
            _ => {}
        }
    }
}

impl PluginInstance for SaturatorInstance {
    fn initial_parameters_applied(&self) -> bool {
        true
    }

    fn prepare(&mut self, sample_rate: f64, max_block_size: u32) {
        let max_block = (max_block_size as usize).max(1);
        self.gain_smooth = OnePoleSmoother::new(sample_rate, 20.0);
        self.out_smooth = OnePoleSmoother::new(sample_rate, 20.0);
        self.os_left = Oversampler4x::new(max_block);
        self.os_right = Oversampler4x::new(max_block);
        self.drive_buf = vec![db_to_linear(self.drive_db); max_block];
        self.out_buf = vec![db_to_linear(self.output_db); max_block];
        self.max_block = max_block;
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        for event in ctx.parameter_events {
            self.set_parameter(event.parameter_id, event.value);
        }
        crate::effects::pass_inputs(ctx);
        let frames = ctx.frames;
        let (curve, at_4x) = (self.curve, self.at_4x);
        let shift = if at_4x { 2 } else { 1 };
        let (left, right) = ctx.outputs.split_at_mut(1);
        let mut offset = 0;
        while offset < frames {
            let chunk = (frames - offset).min(self.max_block);
            for n in 0..chunk {
                self.drive_buf[n] = self.gain_smooth.next_sample();
                self.out_buf[n] = self.out_smooth.next_sample();
            }
            let drives = &self.drive_buf[..chunk];
            let outs = &self.out_buf[..chunk];
            let mut shaper = |band: &mut [f32]| {
                for (i, x) in band.iter_mut().enumerate() {
                    let idx = i >> shift;
                    *x = shape(*x * drives[idx], curve) * outs[idx];
                }
            };
            let l_slice = &mut left[0][offset..offset + chunk];
            let down = self.os_left.process(l_slice, at_4x, &mut shaper);
            l_slice.copy_from_slice(down);
            let r_slice = &mut right[0][offset..offset + chunk];
            let down = self.os_right.process(r_slice, at_4x, &mut shaper);
            r_slice.copy_from_slice(down);
            offset += chunk;
        }
    }

    fn reset(&mut self) {
        self.os_left.reset();
        self.os_right.reset();
        self.gain_smooth.snap(db_to_linear(self.drive_db));
        self.out_smooth.snap(db_to_linear(self.output_db));
    }

    fn tail_frames(&self) -> u64 {
        0
    }

    fn latency_frames(&self) -> u64 {
        self.os_left.latency_frames()
    }
}
