//! 1 LSB TPDF dither for the 16/24-bit export boundary. Driven by the
//! versioned `pcg32-v1` PRNG from oxitone-core so the same project seed
//! yields byte-identical renders (03-audio-runtime-spec.md §数值精度).
//! RT-safe (no allocation; deterministic PRNG only).

use oxitone_core::Pcg32;

/// Triangular-probability dither + quantizer, ±1 LSB peak-to-peak.
pub struct TpdfDither {
    rng: Pcg32,
}

impl TpdfDither {
    /// `seed` is derived from the project seed by the caller (export node).
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Pcg32::new(seed),
        }
    }

    /// One quantization step for `bits` (16 or 24), treating full scale as
    /// -1..1-LSB.
    pub fn lsb(bits: u8) -> f32 {
        assert!(
            bits == 16 || bits == 24,
            "only 16/24-bit export is dithered"
        );
        1.0 / (1u32 << (bits - 1)) as f32
    }

    /// Add TPDF noise and quantize in place. Float exports and realtime
    /// playback do not pass through the integer output boundary.
    pub fn process(&mut self, buf: &mut [f32], bits: u8) {
        let scale = f64::from(Self::lsb(bits)).recip();
        for x in buf {
            *x = (quantize(*x, scale, Some(self)) / scale) as f32;
        }
    }
}

// Scale, add dither and round in double precision. In particular, f32
// addition can swallow fractional noise near full scale at 24 bits.
#[inline]
fn quantize(sample: f32, scale: f64, dither: Option<&mut TpdfDither>) -> f64 {
    let noise = dither.map_or(0.0, |d| d.rng.next_f64() - d.rng.next_f64());
    (f64::from(sample) * scale + noise)
        .round()
        .clamp(-scale, scale - 1.0)
}

/// Quantize one finite sample for signed 16-bit WAV or FLAC output.
#[inline]
pub fn quantize_i16(sample: f32, dither: Option<&mut TpdfDither>) -> i16 {
    quantize(sample, 32_768.0, dither) as i16
}

/// Quantize one finite sample for signed 24-bit WAV or FLAC output.
#[inline]
pub fn quantize_i24(sample: f32, dither: Option<&mut TpdfDither>) -> i32 {
    quantize(sample, 8_388_608.0, dither) as i32
}

#[cfg(test)]
#[path = "../tests/unit/dither.rs"]
mod tests;
