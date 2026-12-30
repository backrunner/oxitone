//! Full-rate stereo pairs on the insert's sample clock, independent of UI cadence.
use super::vectorscope_trace::Texture;
use std::collections::VecDeque;

// Eight full tap reads bound the history even for unusually high project rates.
const MAX_FRAMES: usize = 8 * 8192;

pub struct VectorscopeState {
    pairs: VecDeque<[f32; 2]>,
    sample_rate: u32,
    pub(super) texture: Texture,
}

#[derive(Debug, PartialEq)]
pub(super) struct Meters {
    pub correlation: Option<f32>,
    pub width_pct: f32,
    pub balance_db: f32,
}

impl VectorscopeState {
    pub(super) fn new(sample_rate: u32) -> Self {
        Self {
            pairs: VecDeque::new(),
            sample_rate,
            texture: Texture::default(),
        }
    }

    // Match the former 1–8 refreshes at nominal 30 Hz, including between settings.
    fn span(&self, persistence: f32) -> usize {
        let seconds = (1. + 7. * persistence.clamp(0., 1.)) / 30.;
        ((self.sample_rate as f32 * seconds).round() as usize).clamp(1, MAX_FRAMES)
    }

    pub(super) fn push(&mut self, interleaved: &[f32]) {
        let (pairs, _) = interleaved.as_chunks::<2>();
        if pairs.is_empty() {
            return;
        }
        let capacity = self.span(1.);
        let incoming = &pairs[pairs.len().saturating_sub(capacity)..];
        let discard = (self.pairs.len() + incoming.len()).saturating_sub(capacity);
        self.pairs.drain(..discard);
        self.pairs.extend(incoming.iter().copied());
        self.texture.invalidate();
    }

    pub(super) fn trail(&self, persistence: f32) -> impl Iterator<Item = ([f32; 2], f32)> + '_ {
        let span = self.span(persistence);
        self.pairs
            .iter()
            .rev()
            .take(span)
            .enumerate()
            .map(move |(age, &pair)| (pair, 1. - age as f32 / span as f32))
    }

    /// Integrate raw powers over the last 100 ms before normalizing. Zoom and
    /// persistence affect the plot only. At startup use just the available frames.
    pub(super) fn meters(&self) -> Option<Meters> {
        let count = self
            .pairs
            .len()
            .min((self.sample_rate / 10).max(1) as usize);
        let (mut ll, mut rr, mut lr, mut ss) = (0., 0., 0., 0.);
        for &[left, right] in self.pairs.iter().rev().take(count) {
            let (l, r) = (f64::from(left), f64::from(right));
            ll += l * l;
            rr += r * r;
            lr += l * r;
            ss += (l - r) * (l - r) * 0.25;
        }
        let floor = count as f64 * 1e-12;
        if ll.max(rr) <= floor {
            return None;
        }
        let correlation =
            (ll.min(rr) > floor).then(|| (lr / (ll * rr).sqrt()).clamp(-1., 1.) as f32);
        let total_ms = (ll + rr) * 0.5;
        Some(Meters {
            correlation,
            width_pct: (100. * (ss / total_ms).sqrt()).min(100.) as f32,
            balance_db: (10. * (rr / ll).log10()).clamp(-24., 24.) as f32,
        })
    }
}

#[cfg(test)]
#[path = "../../tests/unit/visualizer/vectorscope.rs"]
mod tests;
