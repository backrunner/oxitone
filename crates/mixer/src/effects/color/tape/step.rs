//! Parameter table and 2x-oversampled per-sample tape step for `oxitone.tape`.

use std::sync::OnceLock;

use oxitone_graph::{PluginCapabilities, PluginDescriptor};

use crate::effects::controls::Control as C;
use crate::effects::fractional::FractionalDelay;
use crate::effects::oversample::Oversampler2x;

pub(super) const TABLE: [C; 11] = [
    C::choice("speed", "Tape Speed", 1., 1.),
    C::db("driveDb", "Drive", 0., 24., 6.),
    C::bipolar("bias", "Bias", -1., 1., 0.),
    C::db("headBumpDb", "Head Bump", 0., 9., 0.),
    C::hz("headBumpHz", "Bump Freq", 40., 150., 75.),
    C::linear("hfComp", "HF Compression", 0., 1., 0.),
    C::hz("toneHz", "Bandwidth", 1000., 20000., 12000.),
    C::linear("wow", "Wow", 0., 1., 0.15),
    C::linear("flutter", "Flutter", 0., 1., 0.1),
    C::linear("crosstalk", "Crosstalk", 0., 0.2, 0.),
    C::db("outputDb", "Output", -24., 12., 0.),
];

pub(super) fn tape_descriptor() -> &'static PluginDescriptor {
    static D: OnceLock<PluginDescriptor> = OnceLock::new();
    crate::effects::cached_table_descriptor(
        &D,
        "oxitone.tape",
        &TABLE,
        PluginCapabilities::default(),
    )
}

pub(super) struct TapeStepParams {
    pub latency: f64,
    pub rate2x: f64,
    pub drv: f64,
    pub bias: f64,
    pub bias_tanh: f64,
    pub hf_c: f64,
    pub base_tone: f64,
    pub const_coeff: f64,
    pub w_amt: f64,
    pub fl_amt: f64,
    pub hf_det_c: f64,
    pub hf_att: f64,
    pub hf_rel: f64,
    pub dc_c: f64,
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
pub(super) fn step_tape_2x(
    x: &mut f32,
    phase: &mut [f64; 2],
    line: &mut FractionalDelay,
    dc_low: &mut f64,
    low: &mut f64,
    hf_det: &mut f64,
    hf_env: &mut f64,
    p: &TapeStepParams,
) {
    let w = if p.w_amt != 0.0 {
        (std::f64::consts::TAU * phase[0]).sin()
            + 0.2 * (std::f64::consts::TAU * phase[0] * 3.).sin()
    } else {
        0.0
    };
    let fl = if p.fl_amt != 0.0 {
        (std::f64::consts::TAU * phase[1]).sin()
    } else {
        0.0
    };
    let delayed = line.read(p.latency + p.rate2x * (p.w_amt * w + p.fl_amt * fl));
    let raw_driven = (*x as f64 * p.drv + p.bias).tanh() - p.bias_tanh;
    *dc_low += p.dc_c * (raw_driven - *dc_low);
    if dc_low.abs() < 1e-20 {
        *dc_low = 0.;
    }
    let driven = raw_driven - *dc_low;
    let coeff = if p.hf_c == 0.0 {
        p.const_coeff
    } else {
        *hf_det += p.hf_det_c * (driven - *hf_det);
        if hf_det.abs() < 1e-20 {
            *hf_det = 0.;
        }
        let high_part = (driven - *hf_det).abs();
        *hf_env += (high_part - *hf_env)
            * if high_part > *hf_env {
                p.hf_att
            } else {
                p.hf_rel
            };
        if *hf_env < 1e-20 {
            *hf_env = 0.;
        }
        let cutoff =
            (p.base_tone / (1. + p.hf_c * 6. * (*hf_env).min(2.))).clamp(600., p.rate2x * 0.225);
        1. - (-std::f64::consts::TAU * cutoff / p.rate2x).exp()
    };
    *low += coeff * (driven - *low);
    if low.abs() < 1e-20 {
        *low = 0.;
    }
    line.push(*low as f32);
    *x = delayed;
    phase[0] = (phase[0] + 0.37 / p.rate2x).fract();
    phase[1] = (phase[1] + 6.71 / p.rate2x).fract();
}

pub(super) struct UnsettledTapeSlices<'a> {
    pub drive: &'a [f64],
    pub bias: &'a [f64],
    pub hf_comp: &'a [f64],
    pub tone: &'a [f64],
    pub wow: &'a [f64],
    pub flutter: &'a [f64],
    pub speed15: &'a [bool],
}

#[allow(clippy::too_many_arguments)]
pub(super) fn process_tape_channel_2x(
    os: &mut Oversampler2x,
    ch_buf: &mut [f32],
    phase: &mut [f64; 2],
    line: &mut FractionalDelay,
    dc_low: &mut f64,
    low: &mut f64,
    hf_det: &mut f64,
    hf_env: &mut f64,
    settled: bool,
    settled_params: &TapeStepParams,
    slices: &UnsettledTapeSlices<'_>,
) {
    let rate2x = settled_params.rate2x;
    let output = os.process_roundtrip(ch_buf, &mut |band| {
        for (i, x) in band.iter_mut().enumerate() {
            if settled {
                step_tape_2x(x, phase, line, dc_low, low, hf_det, hf_env, settled_params);
            } else {
                let idx = i / 2;
                let b = slices.bias[idx];
                let bt = slices.tone[idx] * if slices.speed15[idx] { 0.82 } else { 1. };
                let cc = if slices.hf_comp[idx] == 0.0 {
                    1. - (-std::f64::consts::TAU * bt.clamp(600., rate2x * 0.225) / rate2x).exp()
                } else {
                    0.0
                };
                let p = TapeStepParams {
                    drv: slices.drive[idx],
                    bias: b,
                    bias_tanh: b.tanh(),
                    hf_c: slices.hf_comp[idx],
                    base_tone: bt,
                    const_coeff: cc,
                    w_amt: 0.001 * slices.wow[idx],
                    fl_amt: 0.00012 * slices.flutter[idx],
                    ..*settled_params
                };
                step_tape_2x(x, phase, line, dc_low, low, hf_det, hf_env, &p);
            }
        }
    });
    ch_buf.copy_from_slice(output);
}
