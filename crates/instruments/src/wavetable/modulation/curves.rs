//! Note-synced bipolar control curves. Each knot is a normal automatable parameter.
use crate::params::{enum_spec, spec};
use oxitone_core::wire::{
    ParameterMapping as Map, ParameterSmoothing as Smooth, ParameterSpec, ParameterUnit as Unit,
};

pub const SIZE: usize = 20;

/// UI display of the same authored shape before any modulation is applied.
pub fn preview_drawn_lfo(points: &[f32], one_shot: bool, linear: bool) -> Vec<f32> {
    let count = points.len().clamp(2, 16);
    let mut curve = Curve {
        increment: 0.,
        count,
        points: [0.; 16],
        one_shot,
        linear,
    };
    for (dst, src) in curve.points.iter_mut().zip(points) {
        *dst = src.clamp(-1., 1.);
    }
    (0..=192).map(|i| curve.value(i as f64 / 192.)).collect()
}

pub fn parameters(id: &str) -> Vec<ParameterSpec> {
    let mut controls = vec![
        spec(
            &format!("{id}.beats"),
            "Cycle",
            Unit::Beats,
            0.0625,
            32.,
            1.,
            Smooth::None,
            Map::Log,
        ),
        enum_spec(&format!("{id}.mode"), "Playback", 0., 1., 0.),
        enum_spec(&format!("{id}.interpolation"), "Interpolation", 0., 1., 0.),
        enum_spec(&format!("{id}.count"), "Points", 2., 16., 4.),
    ];
    for i in 1..=16 {
        controls.push(spec(
            &format!("{id}.point{i}"),
            &format!("Point {i}"),
            Unit::Normalized,
            -1.,
            1.,
            [0., 1., 0., -1.][(i - 1) % 4],
            Smooth::None,
            Map::Bipolar,
        ));
    }
    controls
}

#[derive(Clone, Copy)]
pub struct Curve {
    increment: f64,
    one_shot: bool,
    linear: bool,
    count: usize,
    points: [f32; 16],
}

impl Curve {
    pub fn new(v: &[f64], bpm: f64, sample_rate: f64) -> Self {
        Self {
            increment: bpm / (60. * sample_rate * v[0]),
            one_shot: v[1] != 0.,
            linear: v[2] != 0.,
            count: v[3] as usize,
            points: std::array::from_fn(|i| v[i + 4] as f32),
        }
    }

    #[inline]
    pub fn advance(&self, phase: &mut f64, frames: f64) {
        let next = *phase + self.increment * frames;
        *phase = if self.one_shot {
            next.min(1.)
        } else {
            next.fract()
        };
    }

    #[inline]
    pub fn value(&self, phase: f64) -> f32 {
        let segments = self.count - usize::from(self.one_shot);
        let index = phase * segments as f64;
        let i = (index as usize).min(segments - 1);
        let j = if i + 1 == self.count { 0 } else { i + 1 };
        let t = (index - i as f64) as f32;
        let blend = if self.linear {
            t
        } else {
            t * t * (3. - 2. * t)
        };
        self.points[i] + (self.points[j] - self.points[i]) * blend
    }
}
