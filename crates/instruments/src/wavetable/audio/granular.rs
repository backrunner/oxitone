//! Band-limited mip-pyramid construction and cubic/fractional-mip grain reader.
use oxitone_dsp::oversample::{lowpass_taps, TAPS};

pub(super) fn mips(pcm: &[f64]) -> Vec<Vec<f32>> {
    let mut levels = vec![pcm.iter().map(|x| *x as f32).collect::<Vec<_>>()];
    let taps = lowpass_taps();
    while levels.last().unwrap().len() >= 64 {
        let x = levels.last().unwrap();
        let n = x.len();
        let m = n / 2;
        let y = if n.is_multiple_of(2) {
            (0..m)
                .map(|i| {
                    taps.iter()
                        .enumerate()
                        .map(|(j, t)| t * x[(2 * i + j + n - TAPS / 2) % n] as f64)
                        .sum::<f64>() as f32
                })
                .collect()
        } else {
            let filtered: Vec<f32> = (0..n)
                .map(|i| {
                    taps.iter()
                        .enumerate()
                        .map(|(j, t)| t * x[(i + j + n - TAPS / 2) % n] as f64)
                        .sum::<f64>() as f32
                })
                .collect();
            (0..m)
                .map(|i| read(&filtered, i as f64 / m as f64))
                .collect()
        };
        levels.push(y);
    }
    levels
}

pub(super) fn read(samples: &[f32], p: f64) -> f32 {
    let n = samples.len();
    let pos = p.rem_euclid(1.) * n as f64;
    let k = (pos as usize) % n;
    let t = pos.fract() as f32;
    let [a, b, c, d] = [n - 1, 0, 1, 2].map(|j| samples[(k + j) % n]);
    b + 0.5 * t * ((c - a) + t * ((2. * a - 5. * b + 4. * c - d) + t * (3. * (b - c) + d - a)))
}

#[inline]
pub(super) fn read_mip(levels: &[Vec<f32>], mip_lo: usize, blend_hi: f32, p: f64) -> f32 {
    let Some(lo) = levels.get(mip_lo) else {
        return 0.;
    };
    if blend_hi <= 0.0 {
        return read(lo, p);
    }
    let Some(hi) = levels.get(mip_lo + 1) else {
        return read(lo, p) * (1.0 - blend_hi);
    };
    if blend_hi >= 1.0 {
        read(hi, p)
    } else {
        let a = read(lo, p);
        let b = read(hi, p);
        a + (b - a) * blend_hi
    }
}
