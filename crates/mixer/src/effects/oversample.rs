//! 2x polyphase oversampling for nonlinear processors
//! (03-audio-runtime-spec.md §数值精度: Clipper、带饱和级的 Limit、
//! waveshaper、含反馈的 Phaser 必须 2x/4x oversample). Taps are a 49-tap
//! Blackman-windowed sinc lowpass at 0.9× the base-rate Nyquist, designed on
//! the control thread; `upsample`/`downsample` are RT-safe and allocation
//! free. Round-trip group delay is exactly 24 base-rate frames per stage.

use std::sync::OnceLock;

/// FIR length (odd, so the round-trip latency is an integer frame count).
const TAPS: usize = 49;
const HALF: usize = (TAPS - 1) / 2;

/// 49-tap Blackman-windowed sinc lowpass at 0.9× the base-rate Nyquist, DC
/// sum 1. Control thread (transcendental math); shared by the oversampling
/// stages and the true-peak meter's composite 4x phase bank.
pub(crate) fn lowpass_taps() -> [f64; TAPS] {
    let mut taps = [0.0f64; TAPS];
    let fc = 0.225; // 0.9 * base Nyquist, in cycles per 2x-rate sample
    let mut sum = 0.0;
    for (i, tap) in taps.iter_mut().enumerate() {
        let n = i as f64 - HALF as f64;
        let sinc = if n == 0.0 {
            2.0 * fc
        } else {
            (2.0 * core::f64::consts::PI * fc * n).sin() / (core::f64::consts::PI * n)
        };
        let window = 0.42
            - 0.5 * (2.0 * core::f64::consts::PI * i as f64 / (TAPS - 1) as f64).cos()
            + 0.08 * (4.0 * core::f64::consts::PI * i as f64 / (TAPS - 1) as f64).cos();
        *tap = sinc * window;
        sum += *tap;
    }
    for tap in taps.iter_mut() {
        *tap /= sum;
    }
    taps
}

/// Forward-ordered `f32` polyphase taps (with ×2 zero-stuffing gain baked into
/// the upsampler branches) so inner loops dot contiguous forward windows and
/// auto-vectorize to 4-wide NEON/SSE FMA.
struct ForwardTaps {
    down: [f32; TAPS],
    up_even: [f32; HALF + 1],
    /// Leading 0 at index 0 aligns `up_odd` with `up_even` over the same
    /// 25-sample input slice `&up_ext[n..n + 25]` for a single fused loop.
    up_odd: [f32; HALF + 1],
}

fn forward_taps() -> &'static ForwardTaps {
    static CACHE: OnceLock<ForwardTaps> = OnceLock::new();
    CACHE.get_or_init(|| {
        let taps = lowpass_taps();
        let mut down = [0.0f32; TAPS];
        for j in 0..TAPS {
            down[j] = taps[TAPS - 1 - j] as f32;
        }
        let mut up_even = [0.0f32; HALF + 1];
        for j in 0..=HALF {
            let k = HALF - j;
            up_even[j] = (2.0 * taps[2 * k]) as f32;
        }
        let mut up_odd = [0.0f32; HALF + 1];
        for j in 1..=HALF {
            let k = HALF - j;
            up_odd[j] = (2.0 * taps[2 * k + 1]) as f32;
        }
        ForwardTaps {
            down,
            up_even,
            up_odd,
        }
    })
}

/// One 2x oversampling stage for a single channel.
pub struct Oversampler2x {
    taps: &'static ForwardTaps,
    /// Last HALF base-rate inputs (polyphase upsampler history).
    up_hist: [f32; HALF],
    /// Last TAPS-1 band samples (downsampler FIR history).
    down_hist: [f32; TAPS - 1],
    /// Concat scratch: `up_hist` followed by the current input block, so the
    /// polyphase inner loops read a contiguous slice per block.
    up_ext: Vec<f32>,
    /// Concat scratch: `down_hist` followed by the current band block.
    down_ext: Vec<f32>,
    /// 2x-rate working buffer (upsampled signal, filtered in place).
    band: Vec<f32>,
    /// Base-rate decimated output.
    out: Vec<f32>,
}

impl Oversampler2x {
    /// Control thread: acquires shared taps and allocates scratch for
    /// `max_block` base-rate frames.
    pub fn new(max_block: usize) -> Self {
        Self {
            taps: forward_taps(),
            up_hist: [0.0; HALF],
            down_hist: [0.0; TAPS - 1],
            up_ext: vec![0.0; HALF + max_block],
            down_ext: vec![0.0; TAPS - 1 + 2 * max_block],
            band: vec![0.0; 2 * max_block],
            out: vec![0.0; max_block],
        }
    }

    /// Round-trip latency in base-rate frames: (TAPS-1)/2 = 24.
    pub fn latency_frames(&self) -> u64 {
        (HALF / 2) as u64 * 2 // up (HALF/2 base frames) + down
    }

    pub fn reset(&mut self) {
        self.up_hist = [0.0; HALF];
        self.down_hist = [0.0; TAPS - 1];
    }

    /// Zero-stuff + lowpass into the internal 2x band; returns it for the
    /// nonlinear stage to mutate in place. RT-safe.
    pub fn upsample(&mut self, input: &[f32]) -> &mut [f32] {
        let frames = input.len();
        self.up_ext[..HALF].copy_from_slice(&self.up_hist);
        self.up_ext[HALF..HALF + frames].copy_from_slice(input);
        let up_even = &self.taps.up_even;
        let up_odd = &self.taps.up_odd;
        let up_ext = &self.up_ext;
        for n in 0..frames {
            let w = &up_ext[n..n + HALF + 1];
            let (mut e0, mut e1, mut e2, mut e3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            let (mut o0, mut o1, mut o2, mut o3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for i in 0..(HALF / 4) {
                let b = i * 4;
                let x0 = w[b];
                let x1 = w[b + 1];
                let x2 = w[b + 2];
                let x3 = w[b + 3];
                e0 += x0 * up_even[b];
                e1 += x1 * up_even[b + 1];
                e2 += x2 * up_even[b + 2];
                e3 += x3 * up_even[b + 3];
                o0 += x0 * up_odd[b];
                o1 += x1 * up_odd[b + 1];
                o2 += x2 * up_odd[b + 2];
                o3 += x3 * up_odd[b + 3];
            }
            let x_last = w[HALF];
            self.band[2 * n] = ((e0 + e1) + (e2 + e3)) + x_last * up_even[HALF];
            self.band[2 * n + 1] = ((o0 + o1) + (o2 + o3)) + x_last * up_odd[HALF];
        }
        self.up_hist
            .copy_from_slice(&self.up_ext[frames..frames + HALF]);
        &mut self.band[..2 * frames]
    }

    /// Full round trip: upsample, run `stage` on the 2x band, downsample.
    /// RT-safe.
    pub fn process_roundtrip(
        &mut self,
        input: &[f32],
        stage: &mut dyn FnMut(&mut [f32]),
    ) -> &[f32] {
        let frames = input.len();
        let band = self.upsample(input);
        stage(band);
        self.downsample(frames)
    }

    /// Lowpass the 2x band and decimate back to base rate. RT-safe.
    pub fn downsample(&mut self, frames: usize) -> &[f32] {
        self.down_ext[..TAPS - 1].copy_from_slice(&self.down_hist);
        self.down_ext[TAPS - 1..TAPS - 1 + 2 * frames].copy_from_slice(&self.band[..2 * frames]);
        let down = &self.taps.down;
        let down_ext = &self.down_ext;
        for n in 0..frames {
            let w = &down_ext[2 * n..2 * n + TAPS];
            let (mut s0, mut s1, mut s2, mut s3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for i in 0..((TAPS - 1) / 4) {
                let b = i * 4;
                s0 += w[b] * down[b];
                s1 += w[b + 1] * down[b + 1];
                s2 += w[b + 2] * down[b + 2];
                s3 += w[b + 3] * down[b + 3];
            }
            self.out[n] = ((s0 + s1) + (s2 + s3)) + w[TAPS - 1] * down[TAPS - 1];
        }
        self.down_hist
            .copy_from_slice(&self.down_ext[2 * frames..2 * frames + TAPS - 1]);
        &self.out[..frames]
    }
}

/// Cascaded 4x oversampling (two 2x stages) for one channel. The `shaper`
/// stage selects whether the nonlinearity runs at 4x or, for a cheaper 2x
/// mode, at the intermediate rate — the second stage then stays linear, so
/// latency is identical either way.
pub struct Oversampler4x {
    lo: Oversampler2x,
    hi: Oversampler2x,
}

impl Oversampler4x {
    /// Prepare-owned 4x band, for stereo-linked dynamics.
    pub fn upsample(&mut self, input: &[f32]) -> &mut [f32] {
        self.hi.upsample(self.lo.upsample(input))
    }

    pub fn downsample(&mut self, frames: usize) -> &[f32] {
        let back = self.hi.downsample(2 * frames);
        self.lo.band[..2 * frames].copy_from_slice(back);
        self.lo.downsample(frames)
    }

    pub fn new(max_block: usize) -> Self {
        Self {
            lo: Oversampler2x::new(max_block),
            hi: Oversampler2x::new(2 * max_block),
        }
    }

    /// Constant round-trip latency: 24 + 12 base-rate frames.
    pub fn latency_frames(&self) -> u64 {
        self.lo.latency_frames() + self.hi.latency_frames() / 2
    }

    pub fn reset(&mut self) {
        self.lo.reset();
        self.hi.reset();
    }

    /// Run `nonlinear` on the upsampled band and return base-rate output.
    /// `at_4x` selects the 4x band or the intermediate 2x band (2x mode).
    pub fn process(
        &mut self,
        input: &[f32],
        at_4x: bool,
        nonlinear: &mut dyn FnMut(&mut [f32]),
    ) -> &[f32] {
        let frames = input.len();
        let band2x = self.lo.upsample(input);
        if !at_4x {
            nonlinear(band2x);
        }
        // The second stage always runs (linear in 2x mode) so the reported
        // latency never depends on the oversample parameter.
        let band4x = self.hi.upsample(band2x);
        if at_4x {
            nonlinear(band4x);
        }
        let back2x = self.hi.downsample(2 * frames);
        self.lo.band[..2 * frames].copy_from_slice(back2x);
        self.lo.downsample(frames)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_preserves_dc_and_latency() {
        let mut os = Oversampler2x::new(128);
        assert_eq!(os.latency_frames(), 24);
        let input = [0.5f32; 128];
        let band = os.upsample(&input);
        assert_eq!(band.len(), 256);
        let out = os.downsample(128);
        // After the group delay the constant signal is restored.
        assert!((out[64] - 0.5).abs() < 1e-3, "dc {}", out[64]);
    }

    #[test]
    fn sine_round_trip_is_transparent_below_cutoff() {
        let mut os = Oversampler2x::new(512);
        let sr = 48_000.0f64;
        let input: Vec<f32> = (0..512)
            .map(|i| (2.0 * core::f64::consts::PI * 1000.0 * i as f64 / sr).sin() as f32)
            .collect();
        os.upsample(&input);
        let out = os.downsample(512).to_vec();
        let delay = os.latency_frames() as usize;
        let mut max_err = 0.0f32;
        for i in delay..512 {
            max_err = max_err.max((out[i] - input[i - delay]).abs());
        }
        assert!(max_err < 0.02, "max_err {max_err}");
    }

    #[test]
    fn four_x_latency_is_36_frames() {
        let os = Oversampler4x::new(128);
        assert_eq!(os.latency_frames(), 36);
    }
}
