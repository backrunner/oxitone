//! 2x polyphase oversampling for nonlinear processors
//! (03-audio-runtime-spec.md §数值精度: Clipper、带饱和级的 Limit、
//! waveshaper、含反馈的 Phaser 必须 2x/4x oversample). Taps are a 97-tap
//! Kaiser-windowed half-band lowpass (β = 6.8) centred on the base-rate
//! Nyquist, designed on the control thread; `upsample`/`downsample` are
//! RT-safe, allocation-free, and skip the exact half-band zeros so throughput
//! stays on par with a dense 49-tap filter while keeping 20 kHz flat within
//! 0.01 dB at both 44.1 kHz and 48 kHz. Round-trip group delay is exactly
//! 48 base-rate frames per 2x stage (72 base-rate frames for 4x).

use std::sync::OnceLock;

/// FIR length (odd, `TAPS - 1` divisible by 8 so half-band odd tap counts
/// divide cleanly by 4 for SIMD auto-vectorization).
pub const TAPS: usize = 97;
const HALF: usize = (TAPS - 1) / 2;
/// Number of non-zero symmetric odd taps (`HALF / 2` on each side of center).
const ODD_TAPS: usize = HALF;
/// Round-trip base-rate latency of one 2x oversampling stage.
pub const LATENCY_2X: usize = HALF;
/// Round-trip base-rate latency of cascaded 4x oversampling (`lo` + `hi/2`).
pub const LATENCY_4X: usize = HALF + HALF / 2;

/// Kaiser shape for >70 dB stopband attenuation at 24.1 kHz+ (44.1 kHz) and
/// >76 dB at 28 kHz+ (48 kHz), with <= 0.003 dB ripple to 20 kHz.
const KAISER_BETA: f64 = 6.8;

/// Zeroth-order modified Bessel function of the first kind, by its power series.
fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..40 {
        term *= (x / (2.0 * k as f64)).powi(2);
        sum += term;
    }
    sum
}

/// 97-tap Kaiser-windowed half-band lowpass, DC sum 1. Every nonzero even
/// offset from center is identically 0; the center tap is 0.5. Shared by the
/// oversampling stages and the true-peak meter's composite 4x phase bank.
pub fn lowpass_taps() -> [f64; TAPS] {
    let mut taps = [0.0f64; TAPS];
    let fc = 0.25; // base Nyquist, in cycles per 2x-rate sample
    let mut sum = 0.0;
    for (i, tap) in taps.iter_mut().enumerate() {
        let n = i as isize - HALF as isize;
        let sinc = if n == 0 {
            2.0 * fc
        } else if n % 2 == 0 {
            0.0
        } else {
            let nf = n as f64;
            (2.0 * core::f64::consts::PI * fc * nf).sin() / (core::f64::consts::PI * nf)
        };
        let position = n as f64 / HALF as f64;
        let window = bessel_i0(KAISER_BETA * (1.0 - position * position).max(0.0).sqrt())
            / bessel_i0(KAISER_BETA);
        *tap = sinc * window;
        sum += *tap;
    }
    for tap in taps.iter_mut() {
        *tap /= sum;
    }
    taps
}

/// Forward-ordered `f32` half-band taps skipping the exact zeros:
/// - In `upsample`, the even output phase (`band[2*n]`) is a pure delay of
///   `HALF / 2` base-rate samples scaled by `center_up` (≈ 1.0); the odd
///   output phase (`band[2*n + 1]`) dots `ODD_TAPS` contiguous base samples
///   against `up_odd`.
/// - In `downsample`, only the center tap (`w[HALF] * center_down`) and the
///   `ODD_TAPS` odd-indexed samples (`w[2*j + 1] * down_odd[j]`) are nonzero.
struct HalfBandTaps {
    center_up: f32,
    center_down: f32,
    up_odd: [f32; ODD_TAPS],
    down_odd: [f32; ODD_TAPS],
}

fn half_band_taps() -> &'static HalfBandTaps {
    static CACHE: OnceLock<HalfBandTaps> = OnceLock::new();
    CACHE.get_or_init(|| {
        let taps = lowpass_taps();
        // Exact branch-balanced polyphase normalization: even and odd phases
        // each sum to exact unity (upsample) and 0.5 (downsample), eliminating
        // residual 2x-Nyquist ripple on DC inputs before high-gain nonlinearities.
        let center_down = 0.5f32;
        let center_up = 1.0f32;
        let odd_sum: f64 = (0..ODD_TAPS).map(|k| taps[2 * k + 1]).sum();
        let odd_scale = if odd_sum > 0.0 { 0.5 / odd_sum } else { 1.0 };
        let mut up_odd = [0.0f32; ODD_TAPS];
        let mut down_odd = [0.0f32; ODD_TAPS];
        for j in 0..ODD_TAPS {
            // Upsample odd phase aligns with base window `&up_ext[n + 1 .. n + 1 + ODD_TAPS]`
            // matching `up_odd[j] = 2 * taps[2 * (HALF - 1 - j) + 1]`.
            let k = ODD_TAPS - 1 - j;
            up_odd[j] = (2.0 * taps[2 * k + 1] * odd_scale) as f32;
            // Downsample odd tap `2 * j + 1` reads `taps[TAPS - 1 - (2 * j + 1)]`.
            down_odd[j] = (taps[TAPS - 2 - 2 * j] * odd_scale) as f32;
        }
        HalfBandTaps {
            center_up,
            center_down,
            up_odd,
            down_odd,
        }
    })
}

/// One 2x oversampling stage for a single channel.
pub struct Oversampler2x {
    taps: &'static HalfBandTaps,
    /// Last HALF base-rate inputs (polyphase upsampler history).
    up_hist: [f32; HALF],
    /// Last TAPS-1 band samples (downsampler FIR history).
    down_hist: [f32; TAPS - 1],
    /// Concat scratch: `up_hist` followed by the current input block.
    up_ext: Vec<f32>,
    /// Concat scratch: `down_hist` followed by the current band block.
    down_ext: Vec<f32>,
    /// 2x-rate working buffer (upsampled signal, filtered in place).
    band: Vec<f32>,
    /// Base-rate decimated output.
    out: Vec<f32>,
}

impl Oversampler2x {
    /// Direct synthesis at 2x bypasses the interpolation stage.
    pub fn synthesis_band(&mut self, frames: usize) -> &mut [f32] {
        &mut self.band[..2 * frames]
    }

    /// Control thread: acquires shared taps and allocates scratch for
    /// `max_block` base-rate frames.
    pub fn new(max_block: usize) -> Self {
        Self {
            taps: half_band_taps(),
            up_hist: [0.0; HALF],
            down_hist: [0.0; TAPS - 1],
            up_ext: vec![0.0; HALF + max_block],
            down_ext: vec![0.0; TAPS - 1 + 2 * max_block],
            band: vec![0.0; 2 * max_block],
            out: vec![0.0; max_block],
        }
    }

    /// Round-trip latency in base-rate frames: `(TAPS - 1) / 2 = 48`.
    pub fn latency_frames(&self) -> u64 {
        LATENCY_2X as u64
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
        for (dst, &src) in self.up_ext[HALF..HALF + frames].iter_mut().zip(input) {
            *dst = if src.is_finite() { src } else { 0.0 };
        }
        let up_odd = &self.taps.up_odd;
        let center_up = self.taps.center_up;
        let up_ext = &self.up_ext;
        let center_off = HALF / 2;
        for n in 0..frames {
            self.band[2 * n] = up_ext[n + center_off] * center_up;
            let w = &up_ext[n + 1..n + 1 + ODD_TAPS];
            let (mut o0, mut o1, mut o2, mut o3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for i in 0..(ODD_TAPS / 4) {
                let b = i * 4;
                o0 += w[b] * up_odd[b];
                o1 += w[b + 1] * up_odd[b + 1];
                o2 += w[b + 2] * up_odd[b + 2];
                o3 += w[b + 3] * up_odd[b + 3];
            }
            self.band[2 * n + 1] = (o0 + o1) + (o2 + o3);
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
        let down_odd = &self.taps.down_odd;
        let center_down = self.taps.center_down;
        let down_ext = &self.down_ext;
        for n in 0..frames {
            let w = &down_ext[2 * n..2 * n + TAPS];
            let (mut s0, mut s1, mut s2, mut s3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for i in 0..(ODD_TAPS / 4) {
                let b = i * 4;
                let wb = 2 * b + 1;
                s0 += w[wb] * down_odd[b];
                s1 += w[wb + 2] * down_odd[b + 1];
                s2 += w[wb + 4] * down_odd[b + 2];
                s3 += w[wb + 6] * down_odd[b + 3];
            }
            self.out[n] = ((s0 + s1) + (s2 + s3)) + w[HALF] * center_down;
        }
        self.down_hist
            .copy_from_slice(&self.down_ext[2 * frames..2 * frames + TAPS - 1]);
        &self.out[..frames]
    }
}

/// Cascaded 4x oversampling (two 2x stages) for one channel.
pub struct Oversampler4x {
    lo: Oversampler2x,
    hi: Oversampler2x,
}

impl Oversampler4x {
    /// Direct synthesis at 4x bypasses both interpolation stages.
    pub fn synthesis_band(&mut self, frames: usize) -> &mut [f32] {
        self.hi.synthesis_band(2 * frames)
    }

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

    /// Constant round-trip latency: 48 + 24 = 72 base-rate frames.
    pub fn latency_frames(&self) -> u64 {
        LATENCY_4X as u64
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
#[path = "../tests/unit/oversample.rs"]
mod tests;
