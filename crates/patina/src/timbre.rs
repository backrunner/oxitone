//! Seven acoustic medium contours (Flat, Vinyl, Cassette, Tube Radio, Telephone,
//! Small Speaker, Dark Felt) plus continuously running Low-Cut and High-Cut filters.

use crate::biquad::{Coeffs, FilterKind, StereoBiquad};

#[cfg(test)]
#[path = "../tests/unit/timbre.rs"]
mod tests;

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct TimbreParams {
    pub profile: u8,
    pub amount: f64,
    pub low_cut_hz: f64,
    pub high_cut_hz: f64,
    pub resonance: f64,
}

impl TimbreParams {
    #[inline]
    pub fn from_controls(c: &[f64; crate::controls::PARAM_COUNT]) -> Self {
        use crate::controls::*;
        Self {
            profile: c[IDX_TIMBRE_PROFILE] as u8,
            amount: c[IDX_TIMBRE_AMOUNT],
            low_cut_hz: c[IDX_LOW_CUT_HZ],
            high_cut_hz: c[IDX_HIGH_CUT_HZ],
            resonance: c[IDX_TIMBRE_RESONANCE],
        }
    }
}

#[derive(Clone)]
pub(crate) struct TimbreStage {
    rate: f64,
    hp: StereoBiquad,
    lp: StereoBiquad,
    contour: [StereoBiquad; 3],
    prev_contour: [StereoBiquad; 3],
    hp_c: Coeffs,
    lp_c: Coeffs,
    contour_c: [Coeffs; 3],
    prev_contour_c: [Coeffs; 3],
    cached: Option<TimbreParams>,
    active_profile: Option<u8>,
    xfade_rem: u32,
    xfade_len: u32,
    tick: u8,
}

impl Default for TimbreStage {
    fn default() -> Self {
        Self {
            rate: 48_000.0,
            hp: StereoBiquad::default(),
            lp: StereoBiquad::default(),
            contour: [StereoBiquad::default(); 3],
            prev_contour: [StereoBiquad::default(); 3],
            hp_c: Coeffs::unity(),
            lp_c: Coeffs::unity(),
            contour_c: [Coeffs::unity(); 3],
            prev_contour_c: [Coeffs::unity(); 3],
            cached: None,
            active_profile: None,
            xfade_rem: 0,
            xfade_len: 240,
            tick: 0,
        }
    }
}

fn design_profile(rate: f64, profile: u8, amt: f64) -> [Coeffs; 3] {
    if profile == 0 || amt <= 1e-4 {
        return [Coeffs::unity(); 3];
    }
    match profile {
        1 => [
            // Vinyl: platter resonance + cartridge presence + worn stylus HF rolloff.
            Coeffs::design(FilterKind::Peak, rate, 92.0, 1.15, 4.6 * amt),
            Coeffs::design(FilterKind::Peak, rate, 2650.0, 0.90, 2.8 * amt),
            Coeffs::design(FilterKind::HighShelf, rate, 7400.0, 0.75, -7.0 * amt),
        ],
        2 => [
            // Cassette: Type-I head bump + ferric mid warmth + soft azimuth rolloff.
            Coeffs::design(FilterKind::Peak, rate, 125.0, 1.10, 4.2 * amt),
            Coeffs::design(FilterKind::Peak, rate, 1450.0, 0.85, 2.6 * amt),
            Coeffs::design(FilterKind::HighShelf, rate, 5600.0, 0.80, -9.0 * amt),
        ],
        3 => [
            // Tube Radio: tight tabletop cabinet bass cut, warm 1.15 kHz vocal focus, steep top cut.
            Coeffs::design(FilterKind::LowShelf, rate, 270.0, 0.88, -18.0 * amt),
            Coeffs::design(FilterKind::Peak, rate, 1150.0, 1.45, 6.8 * amt),
            Coeffs::design(FilterKind::HighShelf, rate, 3300.0, 0.90, -20.0 * amt),
        ],
        4 => [
            // Telephone: narrowband 440–2750 Hz vocal band focus.
            Coeffs::design(FilterKind::LowShelf, rate, 450.0, 0.95, -24.0 * amt),
            Coeffs::design(FilterKind::Peak, rate, 1380.0, 1.80, 8.2 * amt),
            Coeffs::design(FilterKind::HighShelf, rate, 2700.0, 0.95, -24.0 * amt),
        ],
        5 => [
            // Small Speaker: compact enclosure bass rolloff, baffle mid scoop, paper cone peak.
            Coeffs::design(FilterKind::LowShelf, rate, 220.0, 1.10, -15.0 * amt),
            Coeffs::design(FilterKind::Peak, rate, 920.0, 1.25, -4.5 * amt),
            Coeffs::design(FilterKind::Peak, rate, 2450.0, 1.35, 5.8 * amt),
        ],
        _ => [
            // Dark Felt: intimate lo-fi low bloom, softened hammer transient mids, deep top damping.
            Coeffs::design(FilterKind::LowShelf, rate, 170.0, 0.80, 3.6 * amt),
            Coeffs::design(FilterKind::Peak, rate, 2350.0, 1.00, -3.6 * amt),
            Coeffs::design(FilterKind::HighShelf, rate, 3600.0, 0.72, -12.0 * amt),
        ],
    }
}

#[inline]
fn run_chain(
    stages: &mut [StereoBiquad; 3],
    coeffs: &[Coeffs; 3],
    mut frame: [f64; 2],
) -> [f64; 2] {
    for (stage, c) in stages.iter_mut().zip(coeffs.iter()) {
        frame = stage.process(frame, c);
    }
    frame
}

impl TimbreStage {
    pub fn prepare(&mut self, sample_rate: f64) {
        self.rate = sample_rate.max(8_000.0);
        self.xfade_len = (self.rate * 0.005).round().max(1.0) as u32;
        self.cached = None;
        self.reset();
    }

    pub fn reset(&mut self) {
        self.hp.reset();
        self.lp.reset();
        for b in &mut self.contour {
            b.reset();
        }
        for b in &mut self.prev_contour {
            b.reset();
        }
        self.active_profile = None;
        self.xfade_rem = 0;
        self.tick = 0;
    }

    fn update_coeffs(&mut self, p: &TimbreParams) {
        let base_q = std::f64::consts::FRAC_1_SQRT_2;
        let res_boost = 2.1 * p.resonance.powf(1.35);
        // Smoothly relax Q -> Butterworth 1/sqrt(2) near the extreme 20 Hz / 20 kHz bypass stops
        // so endpoint bypass crossfades never create resonant phase-cancellation notches.
        let hp_q_scale = ((p.low_cut_hz - 20.0) / 4.0).clamp(0.0, 1.0);
        let lp_q_scale = ((20_000.0 - p.high_cut_hz) / 400.0).clamp(0.0, 1.0);
        self.hp_c = Coeffs::design(
            FilterKind::Highpass,
            self.rate,
            p.low_cut_hz,
            base_q + res_boost * hp_q_scale,
            0.0,
        );
        self.lp_c = Coeffs::design(
            FilterKind::Lowpass,
            self.rate,
            p.high_cut_hz,
            base_q + res_boost * lp_q_scale,
            0.0,
        );
        self.contour_c = design_profile(self.rate, p.profile, p.amount);
        self.cached = Some(*p);
    }

    #[inline]
    pub fn process(&mut self, mut frame: [f64; 2], p: &TimbreParams, moving: bool) -> [f64; 2] {
        match self.active_profile {
            None => {
                self.active_profile = Some(p.profile);
                self.xfade_rem = 0;
            }
            Some(cur) if cur != p.profile => {
                self.prev_contour = self.contour;
                self.prev_contour_c = self.contour_c;
                for b in &mut self.contour {
                    b.reset();
                }
                self.active_profile = Some(p.profile);
                self.xfade_rem = self.xfade_len;
            }
            Some(_) => {}
        }

        let needs_design = match self.cached {
            None => true,
            Some(prev) => {
                prev.profile != p.profile || ((!moving || (self.tick & 7) == 0) && prev != *p)
            }
        };
        if needs_design {
            self.update_coeffs(p);
        }
        self.tick = self.tick.wrapping_add(1);

        // Keep HP running continuously so states never freeze; crossfade only in the 20.00..20.20 Hz stop.
        let hp_out = self.hp.process(frame, &self.hp_c);
        let hp_mix = ((p.low_cut_hz - 20.0) / 0.20).clamp(0.0, 1.0);
        frame = [
            frame[0] + hp_mix * (hp_out[0] - frame[0]),
            frame[1] + hp_mix * (hp_out[1] - frame[1]),
        ];

        let new_out = if p.profile != 0 && p.amount > 1e-4 {
            run_chain(&mut self.contour, &self.contour_c, frame)
        } else {
            for b in &mut self.contour {
                b.reset();
            }
            frame
        };
        frame = if self.xfade_rem > 0 {
            let old_out = run_chain(&mut self.prev_contour, &self.prev_contour_c, frame);
            self.xfade_rem -= 1;
            let alpha = 1.0 - f64::from(self.xfade_rem) / f64::from(self.xfade_len);
            [
                old_out[0] + alpha * (new_out[0] - old_out[0]),
                old_out[1] + alpha * (new_out[1] - old_out[1]),
            ]
        } else {
            new_out
        };

        // Keep LP running continuously so states never freeze; crossfade only in the 19960..20000 Hz stop.
        let lp_out = self.lp.process(frame, &self.lp_c);
        let lp_mix = ((20_000.0 - p.high_cut_hz) / 40.0).clamp(0.0, 1.0);
        [
            frame[0] + lp_mix * (lp_out[0] - frame[0]),
            frame[1] + lp_mix * (lp_out[1] - frame[1]),
        ]
    }
}
