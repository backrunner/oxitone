//! 2x polyphase oversampling for nonlinear processors
//! (03-audio-runtime-spec.md §数值精度: Clipper、带饱和级的 Limit、
//! waveshaper、含反馈的 Phaser 必须 2x/4x oversample). Taps are a 97-tap
//! Kaiser-windowed half-band lowpass (β = 7.03) centred on the base-rate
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
/// >76 dB at 28 kHz+ (48 kHz) after balancing the two polyphase branches.
const KAISER_BETA: f64 = 7.03;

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
    let denom = bessel_i0(KAISER_BETA);
    // Keep the even phase a pure delay. Normalizing the entire prototype
    // would modulate a DC input at Nyquist in the 4x true-peak meter.
    taps[HALF] = 0.5;
    let mut odd_sum = 0.0;
    for (i, tap) in taps.iter_mut().enumerate().skip(1).step_by(2) {
        let n = i as f64 - HALF as f64;
        let sinc = (2.0 * core::f64::consts::PI * fc * n).sin() / (core::f64::consts::PI * n);
        let position = n / HALF as f64;
        let window = bessel_i0(KAISER_BETA * (1.0 - position * position).max(0.0).sqrt()) / denom;
        *tap = sinc * window;
        odd_sum += *tap;
    }
    for tap in taps.iter_mut().skip(1).step_by(2) {
        *tap *= 0.5 / odd_sum;
    }
    taps
}

/// Forward-ordered `f32` half-band taps skipping the exact zeros:
/// - In `upsample`, the even output phase (`band[2*n]`) is a pure delay of
///   `HALF / 2` base-rate samples scaled by `center_up` (1.0); the odd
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
        let center_down = taps[HALF] as f32;
        let center_up = 2.0 * center_down;
        let mut up_odd = [0.0f32; ODD_TAPS];
        let mut down_odd = [0.0f32; ODD_TAPS];
        for j in 0..ODD_TAPS {
            // Upsample odd phase aligns with base window `&up_ext[n + 1 .. n + 1 + ODD_TAPS]`
            // matching `up_odd[j] = 2 * taps[2 * (HALF - 1 - j) + 1]`.
            let k = ODD_TAPS - 1 - j;
            up_odd[j] = (2.0 * taps[2 * k + 1]) as f32;
            // Downsample odd tap `2 * j + 1` reads `taps[TAPS - 1 - (2 * j + 1)]`.
            down_odd[j] = taps[TAPS - 2 - 2 * j] as f32;
        }
        HalfBandTaps {
            center_up,
            center_down,
            up_odd,
            down_odd,
        }
    })
}

/// Both directions convolve a contiguous odd phase. Keep the same four
/// reduction lanes across scalar, SIMD and variable-length host blocks.
#[inline(always)]
fn dot_odd(w: &[f32], taps: &[f32; ODD_TAPS]) -> f32 {
    let mut sums = [0.0; 4];
    for i in 0..ODD_TAPS / 4 {
        for (lane, sum) in sums.iter_mut().enumerate() {
            let k = 4 * i + lane;
            *sum += w[k] * taps[k];
        }
    }
    (sums[0] + sums[1]) + (sums[2] + sums[3])
}

/// One 2x oversampling stage for a single channel.
pub struct Oversampler2x {
    taps: &'static HalfBandTaps,
    /// Each extended buffer retains the previous filter tail at its front.
    up_ext: Vec<f32>,
    /// Packed odd samples for the FIR and even samples for the center delay.
    down_odd: Vec<f32>,
    down_even: Vec<f32>,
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
            up_ext: vec![0.0; HALF + max_block],
            down_odd: vec![0.0; ODD_TAPS + max_block],
            down_even: vec![0.0; HALF / 2 + max_block],
            band: vec![0.0; 2 * max_block],
            out: vec![0.0; max_block],
        }
    }

    /// Round-trip latency in base-rate frames: `(TAPS - 1) / 2 = 48`.
    pub fn latency_frames(&self) -> u64 {
        LATENCY_2X as u64
    }

    pub fn reset(&mut self) {
        self.up_ext[..HALF].fill(0.0);
        self.down_odd[..ODD_TAPS].fill(0.0);
        self.down_even[..HALF / 2].fill(0.0);
    }

    /// Zero-stuff + lowpass into the internal 2x band; returns it for the
    /// nonlinear stage to mutate in place. RT-safe.
    pub fn upsample(&mut self, input: &[f32]) -> &mut [f32] {
        let frames = input.len();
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
            self.band[2 * n + 1] = dot_odd(w, up_odd);
        }
        self.up_ext.copy_within(frames..frames + HALF, 0);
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
        let (pairs, _) = self.band[..2 * frames].as_chunks::<2>();
        for (i, &[even, odd]) in pairs.iter().enumerate() {
            self.down_even[HALF / 2 + i] = even;
            self.down_odd[ODD_TAPS + i] = odd;
        }
        let taps = self.taps;
        for n in 0..frames {
            let w = &self.down_odd[n..n + ODD_TAPS];
            self.out[n] = dot_odd(w, &taps.down_odd) + self.down_even[n] * taps.center_down;
        }
        self.down_even.copy_within(frames..frames + HALF / 2, 0);
        self.down_odd.copy_within(frames..frames + ODD_TAPS, 0);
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
