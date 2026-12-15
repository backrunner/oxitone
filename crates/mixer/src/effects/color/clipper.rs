//! `oxitone.clipper` — hard/soft clipper with fixed 4x oversampling for
//! alias suppression (03-audio-runtime-spec.md §数值精度). The oversampler
//! always runs, so the reported latency (72 frames) is parameter
//! independent. Drive and output gain are smoothed per sample.

use std::sync::OnceLock;

use oxitone_core::wire::{ParameterMapping, ParameterSmoothing, ParameterUnit};
use oxitone_dsp::gain_pan::OnePoleSmoother;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};

use crate::effects::oversample::Oversampler4x;
use crate::effects::{db_to_linear, descriptor, enum_param, param};

pub struct ClipperPlugin;

static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();

impl Plugin for ClipperPlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        oxitone_graph::cached_descriptor(&DESCRIPTOR, || {
            descriptor(
                "oxitone.clipper",
                vec![
                    enum_param("mode", "Mode (0=hard 1=soft)", 0.0, 1.0, 1.0),
                    param(
                        "driveDb",
                        "Drive",
                        ParameterUnit::Db,
                        0.0,
                        36.0,
                        6.0,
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

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(ClipperInstance::new(host.sample_rate, host.max_block_size))
    }

    fn try_create_configured(
        &self,
        host: &HostContext,
        parameters: &std::collections::BTreeMap<String, f64>,
        state: Option<&serde_json::Value>,
    ) -> Result<Box<dyn PluginInstance>, oxitone_core::OxitoneError> {
        crate::effects::reject_state(state)?;
        let mut instance = ClipperInstance::new(host.sample_rate, host.max_block_size);
        for (id, &val) in parameters {
            instance.set_parameter(id, val);
        }
        instance.reset();
        Ok(Box::new(instance))
    }
}

/// Waveshaper applied at 2x rate.
fn shape(x: f32, mode: u8) -> f32 {
    if mode == 0 {
        x.clamp(-1.0, 1.0)
    } else if x.abs() <= 1.0 {
        x - x * x * x / 3.0
    } else {
        x.signum() * (2.0 / 3.0)
    }
}

struct ClipperInstance {
    mode: u8,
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

impl ClipperInstance {
    fn new(sample_rate: f64, max_block_size: u32) -> Self {
        let max_block = (max_block_size as usize).max(1);
        let mut gain_smooth = OnePoleSmoother::new(sample_rate, 20.0);
        gain_smooth.snap(db_to_linear(6.0));
        let mut out_smooth = OnePoleSmoother::new(sample_rate, 20.0);
        out_smooth.snap(1.0);
        Self {
            mode: 1,
            drive_db: 6.0,
            output_db: 0.0,
            gain_smooth,
            out_smooth,
            os_left: Oversampler4x::new(max_block),
            os_right: Oversampler4x::new(max_block),
            drive_buf: vec![db_to_linear(6.0); max_block],
            out_buf: vec![1.0; max_block],
            max_block,
        }
    }

    fn set_parameter(&mut self, id: &str, value: f64) {
        if !value.is_finite() {
            return;
        }
        match id {
            "mode" => self.mode = value.round().clamp(0.0, 1.0) as u8,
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

    /// In-place: `upsample` copies into the internal band before `buf` is
    /// overwritten, so aliasing input/output is safe.
    fn process_channel(
        os: &mut Oversampler4x,
        buf: &mut [f32],
        drives: &[f32],
        outs: &[f32],
        mode: u8,
    ) {
        let frames = buf.len();
        let band = os.upsample(buf);
        for (i, x) in band.iter_mut().enumerate() {
            let idx = i >> 2;
            *x = shape(*x * drives[idx], mode) * outs[idx];
        }
        let down = os.downsample(frames);
        buf.copy_from_slice(down);
    }
}

impl PluginInstance for ClipperInstance {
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
        let (left, right) = ctx.outputs.split_at_mut(1);
        let mut offset = 0;
        while offset < frames {
            let chunk = (frames - offset).min(self.max_block);
            for n in 0..chunk {
                self.drive_buf[n] = self.gain_smooth.next_sample();
                self.out_buf[n] = self.out_smooth.next_sample();
            }
            Self::process_channel(
                &mut self.os_left,
                &mut left[0][offset..offset + chunk],
                &self.drive_buf[..chunk],
                &self.out_buf[..chunk],
                self.mode,
            );
            Self::process_channel(
                &mut self.os_right,
                &mut right[0][offset..offset + chunk],
                &self.drive_buf[..chunk],
                &self.out_buf[..chunk],
                self.mode,
            );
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
