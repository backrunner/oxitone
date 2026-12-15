//! Stereo Mid/Side width, sub-bass mono centering, output trim, and soft safety ceiling.

#[derive(Clone, Copy)]
pub(crate) struct StereoStage {
    side_lp: f64,
    mono_c: f64,
    mono_blend: f64,
}

impl Default for StereoStage {
    fn default() -> Self {
        let mut s = Self {
            side_lp: 0.0,
            mono_c: 0.01,
            mono_blend: 1.0,
        };
        s.update_cutoff(110.0, 48_000.0);
        s
    }
}

impl StereoStage {
    pub fn reset(&mut self) {
        self.side_lp = 0.0;
    }

    #[inline]
    pub fn update_cutoff(&mut self, mono_hz: f64, rate: f64) {
        self.mono_c = 1.0 - (-std::f64::consts::TAU * mono_hz / rate).exp();
        self.mono_blend = ((mono_hz - 20.0) / 10.0).clamp(0.0, 1.0);
    }

    #[inline]
    pub fn process(&mut self, frame: [f64; 2], width: f64, out_gain: f64) -> [f32; 2] {
        let mid = 0.5 * (frame[0] + frame[1]);
        let side = 0.5 * (frame[0] - frame[1]);
        self.side_lp += self.mono_c * (side - self.side_lp);
        if self.side_lp.abs() < 1e-24 {
            self.side_lp = 0.0;
        }
        let side_out = (side - self.mono_blend * self.side_lp) * width;

        [(mid + side_out) * out_gain, (mid - side_out) * out_gain].map(|s| {
            // Preserve linear headroom up to +1.6 dBFS and bound extreme parameter boosts cleanly.
            let a = s.abs();
            let y = if a <= 1.2 {
                s
            } else {
                let excess = a - 1.2;
                s.signum() * (1.2 + excess / (1.0 + 0.55 * excess))
            };
            if y.abs() < 1e-9 {
                0.0
            } else {
                y as f32
            }
        })
    }
}
