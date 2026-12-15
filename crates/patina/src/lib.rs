//! Patina (`oxitone.patina@1.0.0`), a six-stage vintage character and texture processor
//! delivered as a standalone OXP effect plugin.
#![forbid(unsafe_code)]

mod biquad;
mod controls;
mod digital;
mod drift;
mod oversample;
mod saturation;
mod stereo;
mod texture;
mod timbre;

use controls::*;
use digital::{DigitalParams, DigitalStage};
use drift::{DriftParams, DriftStage};
use oversample::LATENCY_2X;
use oxitone_plugin::{HostContext, Plugin, PluginFault, PluginMeta, ProcessBlock, ValidateContext};
use saturation::{SaturationParams, SaturationStage};
use stereo::StereoStage;
use texture::{TextureParams, TextureStage};
use timbre::{TimbreParams, TimbreStage};

pub struct Patina {
    controls: Controls,
    in_gain: f64,
    out_gain: f64,
    sat_params: SaturationParams,
    rate: f64,
    drift: DriftStage,
    saturation: SaturationStage,
    digital: DigitalStage,
    timbre: TimbreStage,
    texture: TextureStage,
    stereo: StereoStage,
    input_env: f64,
    env_att: f64,
    env_rel: f64,
    tail_hold: u64,
    remaining_tail: u64,
    first_frame: bool,
}

impl Default for Patina {
    fn default() -> Self {
        Self::new(Controls::default(), 48_000.0)
    }
}

impl Patina {
    fn refresh_derived(&mut self) {
        let c = &self.controls.current;
        self.in_gain = 10.0_f64.powf(c[IDX_INPUT_DB] / 20.0);
        self.out_gain = 10.0_f64.powf(c[IDX_OUTPUT_DB] / 20.0);
        self.sat_params = SaturationParams::from_controls(
            c[IDX_DRIVE_MODE] as u8,
            c[IDX_DRIVE_DB],
            c[IDX_DRIVE_BIAS],
            c[IDX_DRIVE_COLOR],
            c[IDX_DRIVE_MIX],
        );
        self.stereo.update_cutoff(c[IDX_MONO_LOW_HZ], self.rate);
    }

    fn new(mut controls: Controls, sample_rate: f64) -> Self {
        let rate = if sample_rate.is_finite() && (8_000.0..=768_000.0).contains(&sample_rate) {
            sample_rate
        } else {
            48_000.0
        };
        controls.set_rate(rate);
        let mut s = Self {
            controls,
            in_gain: 1.0,
            out_gain: 1.0,
            sat_params: SaturationParams::from_controls(0, 6.0, 0.15, 0.0, 0.65),
            rate,
            drift: DriftStage::default(),
            saturation: SaturationStage::default(),
            digital: DigitalStage::default(),
            timbre: TimbreStage::default(),
            texture: TextureStage::default(),
            stereo: StereoStage::default(),
            input_env: 0.0,
            env_att: 0.01,
            env_rel: 0.001,
            tail_hold: 10_848,
            remaining_tail: 0,
            first_frame: true,
        };
        s.configure_rate(rate);
        s
    }

    fn configure_rate(&mut self, rate: f64) {
        self.rate = rate;
        self.controls.set_rate(rate);
        self.drift.prepare(rate);
        self.saturation.prepare(rate);
        self.timbre.prepare(rate);
        self.texture.prepare(rate);
        self.env_att = 1.0 - (-1.0 / (0.003 * rate)).exp();
        self.env_rel = 1.0 - (-1.0 / (0.022 * rate)).exp();
        self.tail_hold =
            (self.drift.latency_frames() + LATENCY_2X) as u64 + (rate * 0.22).round() as u64;
        self.refresh_derived();
    }

    #[inline]
    fn tick(&mut self, in_l: f32, in_r: f32) -> [f32; 2] {
        let in_l = if in_l.is_finite() { in_l } else { 0.0 };
        let in_r = if in_r.is_finite() { in_r } else { 0.0 };
        let moving = self.controls.step();
        if moving {
            self.refresh_derived();
        }
        let c = &self.controls.current;
        let x0 = [
            f64::from(in_l) * self.in_gain,
            f64::from(in_r) * self.in_gain,
        ];
        let peak = 0.5 * (x0[0].abs() + x0[1].abs());
        let env_c = if peak > self.input_env {
            self.env_att
        } else {
            self.env_rel
        };
        self.input_env += env_c * (peak - self.input_env);
        if self.input_env < 1e-4 {
            self.input_env = 0.0;
        }
        let in_peak = f64::from(in_l.abs().max(in_r.abs())).max(peak);
        if in_peak > 1e-7 {
            self.remaining_tail = self.tail_hold;
        } else if self.remaining_tail > 0 {
            self.remaining_tail -= 1;
        }

        let x1 = self.drift.process(x0, &DriftParams::from_controls(c));
        let x2 = self.saturation.process(x1, &self.sat_params);
        let x3 = self
            .digital
            .process(x2, self.rate, &DigitalParams::from_controls(c));
        let x4 = self
            .timbre
            .process(x3, &TimbreParams::from_controls(c), moving);
        let noise = self.texture.generate(
            self.input_env,
            &TextureParams {
                kind: c[IDX_NOISE_TYPE] as u8,
                level: c[IDX_NOISE_LEVEL],
                follow: c[IDX_NOISE_FOLLOW],
                tone: c[IDX_NOISE_TONE],
            },
        );
        self.stereo.process(
            [x4[0] + noise[0], x4[1] + noise[1]],
            c[IDX_WIDTH],
            self.out_gain,
        )
    }
}

impl Plugin for Patina {
    const META: PluginMeta = controls::META;

    fn create(host: HostContext<'_>) -> Option<Self> {
        if !host.resources.is_empty() || !host.state_bytes.is_empty() || host.state_schema.is_some()
        {
            return None;
        }
        let mut controls = Controls::default();
        for param in host.initial_parameters {
            controls
                .set_initial(param.parameter_index, param.value)
                .ok()?;
        }
        Some(Self::new(controls, host.sample_rate))
    }

    fn validate_config(ctx: ValidateContext<'_>) -> Result<(), &'static str> {
        if ctx.has_state || !ctx.state_bytes.is_empty() {
            return Err("oxitone.patina does not accept structured state");
        }
        if !ctx.resource_bindings.is_empty() {
            return Err("oxitone.patina does not accept sample resources");
        }
        let mut controls = Controls::default();
        for param in ctx.initial_parameters {
            controls
                .set_initial(param.parameter_index, param.value)
                .map_err(|_| "invalid oxitone.patina parameter")?;
        }
        Ok(())
    }

    fn prepare(&mut self, sample_rate: f64, max_block_size: u32) -> Result<(), PluginFault> {
        if !sample_rate.is_finite()
            || !(8_000.0..=768_000.0).contains(&sample_rate)
            || !(1..=65_536).contains(&max_block_size)
        {
            return Err(PluginFault);
        }
        self.configure_rate(sample_rate);
        self.reset();
        Ok(())
    }

    fn reset(&mut self) {
        self.controls.snap_to_targets();
        self.drift.reset();
        self.saturation.reset();
        self.digital.reset();
        self.timbre.reset();
        self.texture.reset();
        self.stereo.reset();
        self.refresh_derived();
        self.input_env = 0.0;
        self.remaining_tail = 0;
        self.first_frame = true;
    }

    fn latency_frames(&self) -> u64 {
        (self.drift.latency_frames() + LATENCY_2X) as u64
    }

    fn tail_frames(&self) -> u64 {
        self.remaining_tail
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) -> Result<(), PluginFault> {
        let [in_l, in_r] = block.inputs else {
            return Err(PluginFault);
        };
        let [out_l, out_r] = &mut *block.outputs else {
            return Err(PluginFault);
        };
        if !block.notes.is_empty()
            || in_l.len() < block.frames
            || in_r.len() < block.frames
            || out_l.len() < block.frames
            || out_r.len() < block.frames
        {
            return Err(PluginFault);
        }
        let mut params = block.parameters;
        for frame in 0..block.frames {
            let mut changed_discrete = false;
            while let Some((ev, rest)) = params.split_first() {
                if ev.frame_offset as usize != frame {
                    break;
                }
                if self.first_frame {
                    self.controls.set_initial(ev.parameter_index, ev.value)?;
                    changed_discrete = true;
                } else {
                    self.controls.set_live(ev.parameter_index, ev.value)?;
                    if ev.parameter_index as usize == IDX_DRIVE_MODE {
                        changed_discrete = true;
                    }
                }
                params = rest;
            }
            if changed_discrete {
                self.refresh_derived();
            }
            self.first_frame = false;
            [out_l[frame], out_r[frame]] = self.tick(in_l[frame], in_r[frame]);
        }
        if !params.is_empty() {
            return Err(PluginFault);
        }
        Ok(())
    }
}

oxitone_plugin::export_plugin!(Patina);
