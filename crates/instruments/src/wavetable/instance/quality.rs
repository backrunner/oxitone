//! Prepared stereo decimation for synthesis directly at 2x or 4x.
use oxitone_dsp::oversample::{Oversampler2x, Oversampler4x, LATENCY_2X, LATENCY_4X};

pub enum Decimator {
    Double(Box<[Oversampler2x; 2]>),
    Quad(Box<[Oversampler4x; 2]>),
}

impl Decimator {
    pub fn new(factor: usize, frames: usize) -> Option<Self> {
        match factor {
            2 => Some(Self::Double(Box::new(std::array::from_fn(|_| {
                Oversampler2x::new(frames)
            })))),
            4 => Some(Self::Quad(Box::new(std::array::from_fn(|_| {
                Oversampler4x::new(frames)
            })))),
            _ => None,
        }
    }

    pub fn reset(&mut self) {
        match self {
            Self::Double(pair) => pair.iter_mut().for_each(Oversampler2x::reset),
            Self::Quad(pair) => pair.iter_mut().for_each(Oversampler4x::reset),
        }
    }

    pub fn latency(&self) -> u64 {
        // Synthesis uses only the return half of the linear-phase filter.
        match self {
            Self::Double(_) => LATENCY_2X as u64 / 2,
            Self::Quad(_) => LATENCY_4X as u64 / 2,
        }
    }

    pub fn band(&mut self, frames: usize) -> [&mut [f32]; 2] {
        match self {
            Self::Double(pair) => pair.each_mut().map(|os| os.synthesis_band(frames)),
            Self::Quad(pair) => pair.each_mut().map(|os| os.synthesis_band(frames)),
        }
    }

    pub fn finish(&mut self, offset: usize, frames: usize, outputs: &mut [&mut [f32]]) {
        for (i, output) in outputs.iter_mut().take(2).enumerate() {
            let filtered = match self {
                Self::Double(pair) => pair[i].downsample(frames),
                Self::Quad(pair) => pair[i].downsample(frames),
            };
            output[offset..offset + frames].copy_from_slice(filtered);
        }
    }
}
