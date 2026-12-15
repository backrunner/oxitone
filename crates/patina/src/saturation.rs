//! 2x-oversampled multi-circuit analog saturation: Tube, Tape, Transistor, and Transformer.

use crate::oversample::ChannelOversampler;

#[cfg(test)]
#[path = "../tests/unit/saturation.rs"]
mod tests;

#[inline(always)]
fn flush(x: f64) -> f64 {
    if x.abs() < 1e-24 {
        0.0
    } else {
        x
    }
}

#[derive(Clone, Copy)]
pub(crate) struct SaturationParams {
    pub mode: u8,
    pub drive_gain: f64,
    pub makeup: f64,
    pub bias: f64,
    pub color: f64,
    pub mix: f64,
}

impl SaturationParams {
    #[inline]
    pub fn from_controls(mode: u8, drive_db: f64, bias: f64, color: f64, mix: f64) -> Self {
        let drive_gain = 10.0_f64.powf(drive_db / 20.0);
        // Unity small-signal slope at 0 dB drive, smooth perceptual density compensation up to +24 dB.
        let makeup = 1.0 / (1.0 + 0.62 * (drive_gain - 1.0)).powf(0.58);
        Self {
            mode,
            drive_gain,
            makeup,
            bias,
            color,
            mix,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct ShaperState {
    pre_lp: f64,
    post_lp: f64,
    sag_env: f64,
    tape_hf_lp: f64,
    tape_hf_env: f64,
    tape_head_lp: f64,
    flux_lp: f64,
}

impl ShaperState {
    fn clear_circuit(&mut self, mode: u8) {
        match mode {
            0 => self.sag_env = 0.0,
            1 => {
                self.tape_hf_lp = 0.0;
                self.tape_hf_env = 0.0;
                self.tape_head_lp = 0.0;
            }
            2 => {}
            _ => self.flux_lp = 0.0,
        }
    }
}

#[derive(Clone, Default)]
struct ChannelState {
    os: ChannelOversampler,
    shaper: ShaperState,
    dc_x: f64,
    dc_y: f64,
}

#[derive(Clone)]
pub(crate) struct SaturationStage {
    ch: [ChannelState; 2],
    rate_2x: f64,
    tilt_c: f64,
    sag_att: f64,
    sag_rel: f64,
    hf_split_c: f64,
    flux_c: f64,
    dc_pole: f64,
    active_mode: Option<u8>,
    prev_mode: u8,
    xfade_rem_2x: u32,
    xfade_len_2x: u32,
}

impl Default for SaturationStage {
    fn default() -> Self {
        let mut s = Self {
            ch: [ChannelState::default(), ChannelState::default()],
            rate_2x: 96_000.0,
            tilt_c: 0.08,
            sag_att: 0.002,
            sag_rel: 0.0002,
            hf_split_c: 0.2,
            flux_c: 0.01,
            dc_pole: 0.9984,
            active_mode: None,
            prev_mode: 0,
            xfade_rem_2x: 0,
            xfade_len_2x: 192,
        };
        s.prepare(48_000.0);
        s
    }
}

#[inline]
fn triode_curve(u: f64) -> f64 {
    if u >= 0.0 {
        u.tanh()
    } else {
        (u / (1.0 + 0.55 * u.abs())).tanh()
    }
}

#[inline]
fn transistor_curve(u: f64) -> f64 {
    let a = u.abs();
    u / (1.0 + a * a * 0.85 + 0.25 * a).sqrt()
}

#[allow(clippy::too_many_arguments)]
#[inline]
fn eval_circuit(
    st: &mut ShaperState,
    mode: u8,
    x_pre: f64,
    p: &SaturationParams,
    rate_2x: f64,
    sag_att: f64,
    sag_rel: f64,
    hf_split_c: f64,
    flux_c: f64,
) -> f64 {
    match mode {
        0 => {
            // Asymmetric dual-triode with dynamic cathode sag.
            let rect = x_pre.abs();
            let coeff = if rect > st.sag_env { sag_att } else { sag_rel };
            st.sag_env = flush(st.sag_env + coeff * (rect - st.sag_env));
            let eff_gain = p.drive_gain / (1.0 + 0.22 * st.sag_env);
            let b = 0.14 + 0.36 * p.bias;
            (triode_curve(x_pre * eff_gain + b) - triode_curve(b)) * p.makeup
        }
        1 => {
            // Magnetic tape saturation with dynamic high-frequency self-erasure.
            let b = 0.30 * p.bias;
            let sat = ((x_pre * p.drive_gain + b).tanh() - b.tanh()) * p.makeup;
            st.tape_hf_lp = flush(st.tape_hf_lp + hf_split_c * (sat - st.tape_hf_lp));
            let hf_abs = (sat - st.tape_hf_lp).abs();
            let e_c = if hf_abs > st.tape_hf_env {
                sag_att * 2.5
            } else {
                sag_rel * 1.8
            };
            st.tape_hf_env = flush(st.tape_hf_env + e_c * (hf_abs - st.tape_hf_env));
            let squeeze = (p.drive_gain - 0.8).max(0.0) * st.tape_hf_env;
            let head_hz = (20_500.0 / (1.0 + 2.4 * squeeze)).clamp(3_200.0, rate_2x * 0.23);
            let head_c = 1.0 - (-std::f64::consts::TAU * head_hz / rate_2x).exp();
            st.tape_head_lp = flush(st.tape_head_lp + head_c * (sat - st.tape_head_lp));
            st.tape_head_lp
        }
        2 => {
            // Bipolar solid-state / vintage sampler preamp crunch.
            let b = 0.26 * p.bias;
            let g = 1.18 * p.drive_gain;
            (transistor_curve(x_pre * g + b) - transistor_curve(b)) * p.makeup
        }
        _ => {
            // Iron-core transformer: low-frequency magnetic flux drives core saturation.
            st.flux_lp = flush(st.flux_lp + flux_c * (x_pre - st.flux_lp));
            let b = 0.22 * p.bias;
            let core = (x_pre + 0.95 * st.flux_lp) * p.drive_gain + b;
            let flux_only = (0.42 * st.flux_lp * p.drive_gain).tanh();
            ((core.tanh() - b.tanh()) - flux_only * 0.45) * p.makeup
        }
    }
}

impl SaturationStage {
    pub fn prepare(&mut self, sample_rate: f64) {
        let base_rate = sample_rate.max(8_000.0);
        let r2 = base_rate * 2.0;
        self.rate_2x = r2;
        self.tilt_c = 1.0 - (-std::f64::consts::TAU * 1250.0 / r2).exp();
        self.sag_att = 1.0 - (-1.0 / (0.006 * r2)).exp();
        self.sag_rel = 1.0 - (-1.0 / (0.085 * r2)).exp();
        self.hf_split_c = 1.0 - (-std::f64::consts::TAU * 3600.0 / r2).exp();
        self.flux_c = 1.0 - (-std::f64::consts::TAU * 185.0 / r2).exp();
        self.dc_pole = (-std::f64::consts::TAU * 12.0 / base_rate).exp();
        self.xfade_len_2x = ((r2 * 0.002).round().max(2.0) as u32) & !1;
        self.reset();
    }

    pub fn reset(&mut self) {
        for c in &mut self.ch {
            c.os.reset();
            c.shaper = ShaperState::default();
            c.dc_x = 0.0;
            c.dc_y = 0.0;
        }
        self.active_mode = None;
        self.prev_mode = 0;
        self.xfade_rem_2x = 0;
    }

    #[inline]
    pub fn process(&mut self, frame: [f64; 2], p: &SaturationParams) -> [f64; 2] {
        match self.active_mode {
            None => {
                self.active_mode = Some(p.mode);
                self.prev_mode = p.mode;
                self.xfade_rem_2x = 0;
            }
            Some(cur) if cur != p.mode => {
                self.prev_mode = cur;
                self.active_mode = Some(p.mode);
                self.xfade_rem_2x = self.xfade_len_2x;
                for st in &mut self.ch {
                    st.shaper.clear_circuit(p.mode);
                }
            }
            Some(_) => {}
        }

        let tilt_c = self.tilt_c;
        let sag_att = self.sag_att;
        let sag_rel = self.sag_rel;
        let hf_split_c = self.hf_split_c;
        let flux_c = self.flux_c;
        let dc_pole = self.dc_pole;
        let dc_gain = 0.5 * (1.0 + dc_pole);
        let dc_mix = (p.mix * 20.0).clamp(0.0, 1.0);
        let rate_2x = self.rate_2x;
        let prev_mode = self.prev_mode;
        let xfade_rem = self.xfade_rem_2x;
        let inv_xfade = 1.0 / f64::from(self.xfade_len_2x);

        let mut out = [0.0; 2];
        for (idx, &x_in) in frame.iter().enumerate() {
            let st = &mut self.ch[idx];
            let sh = &mut st.shaper;
            let mut sub_rem = xfade_rem;
            let (delayed_dry, wet) = st.os.process_sample(x_in, |x| {
                sh.pre_lp = flush(sh.pre_lp + tilt_c * (x - sh.pre_lp));
                let high = x - sh.pre_lp;
                let x_pre = x + p.color * (0.60 * high - 0.25 * sh.pre_lp);

                let y_new = eval_circuit(
                    sh, p.mode, x_pre, p, rate_2x, sag_att, sag_rel, hf_split_c, flux_c,
                );
                let y_raw = if sub_rem > 0 && prev_mode != p.mode {
                    sub_rem -= 1;
                    let alpha = 1.0 - f64::from(sub_rem) * inv_xfade;
                    let y_old = eval_circuit(
                        sh, prev_mode, x_pre, p, rate_2x, sag_att, sag_rel, hf_split_c, flux_c,
                    );
                    y_old + alpha * (y_new - y_old)
                } else {
                    y_new
                };

                sh.post_lp = flush(sh.post_lp + tilt_c * (y_raw - sh.post_lp));
                y_raw - p.color * 0.28 * (y_raw - sh.post_lp)
            });

            // Blend phase-aligned linear-phase dry and wet before the 12 Hz base-rate DC blocker.
            let blended = delayed_dry + p.mix * (wet - delayed_dry);
            let y_dc = flush(dc_gain * (blended - st.dc_x) + dc_pole * st.dc_y);
            st.dc_x = blended;
            st.dc_y = y_dc;
            out[idx] = blended + dc_mix * (y_dc - blended);
        }
        self.xfade_rem_2x = self.xfade_rem_2x.saturating_sub(2);
        out
    }
}
