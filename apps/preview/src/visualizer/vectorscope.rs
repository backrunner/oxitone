//! Real-time Polar M/S goniometer and Lissajous L/R vectorscope state and stereo metrics.
use std::collections::VecDeque;

pub(super) const MAX_CHUNKS: usize = 8;
const MAX_PER_CHUNK: usize = 512;

#[derive(Default)]
pub struct VectorscopeState {
    chunks: VecDeque<Vec<[f32; 2]>>,
    pub correlation: f32,
    pub signal: bool,
    pub width_pct: f32,
    pub balance_db: f32,
}

impl VectorscopeState {
    pub fn push(&mut self, interleaved: &[f32]) {
        if interleaved.len() < 2 {
            return;
        }
        let total = interleaved.len() / 2;
        let stride = total.div_ceil(MAX_PER_CHUNK);
        let mut chunk = Vec::with_capacity(total.min(MAX_PER_CHUNK));
        let (mut ll, mut rr, mut lr, mut mm, mut ss) =
            (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        for (idx, frame) in interleaved.chunks_exact(2).enumerate() {
            let l = f64::from(frame[0]);
            let r = f64::from(frame[1]);
            ll += l * l;
            rr += r * r;
            lr += l * r;
            let m = 0.5 * (l + r);
            let s = 0.5 * (l - r);
            mm += m * m;
            ss += s * s;
            if idx % stride == 0 && chunk.len() < MAX_PER_CHUNK {
                chunk.push([frame[0], frame[1]]);
            }
        }
        if !chunk.is_empty() {
            if self.chunks.len() >= MAX_CHUNKS {
                self.chunks.pop_front();
            }
            self.chunks.push_back(chunk);
        }
        let denom = (ll * rr).sqrt();
        let corr = if denom > 1e-12 {
            (lr / denom).clamp(-1.0, 1.0) as f32
        } else {
            0.0
        };
        let total_ms = mm + ss;
        let width = if total_ms > 1e-12 {
            ((ss / total_ms).sqrt() * 100.0).clamp(0.0, 100.0) as f32
        } else {
            0.0
        };
        let bal = if ll > 1e-12 || rr > 1e-12 {
            let rms_l = (ll / total as f64).sqrt().max(1e-6);
            let rms_r = (rr / total as f64).sqrt().max(1e-6);
            (20.0 * (rms_r / rms_l).log10()).clamp(-24.0, 24.0) as f32
        } else {
            0.0
        };
        self.signal = total_ms > 1e-12;
        self.correlation = self.correlation * 0.65 + corr * 0.35;
        self.width_pct = self.width_pct * 0.65 + width * 0.35;
        self.balance_db = self.balance_db * 0.65 + bal * 0.35;
    }

    pub(super) fn tail_chunks(&self, keep: usize) -> Vec<Vec<[f32; 2]>> {
        let skip = self.chunks.len().saturating_sub(keep);
        self.chunks.iter().skip(skip).cloned().collect()
    }
}
