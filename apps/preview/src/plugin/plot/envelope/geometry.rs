//! Source ADSR geometry with a stable time axis for the duration of a gesture.
use crate::plugin::{
    controls::parameter_drag::Range,
    plot::graph::handle::{Axis, Handle},
};

#[derive(Clone, Copy)]
pub struct TimeAxis {
    pub hold: f64,
    pub end: f64,
}
impl TimeAxis {
    pub fn new([attack, decay, _, release]: [f64; 4]) -> Self {
        let hold = ((attack + decay + release) * 0.3).max(0.05);
        // Leave room to drag Release to the right before the next automatic zoom.
        let end = ((attack + decay + hold + release) * 1.25).max(0.001);
        Self { hold, end }
    }
    pub fn handles(self, ids: [&str; 4], points: &[(f32, f32)]) -> Vec<Handle> {
        let total = self.end;
        vec![
            Handle {
                auxiliary: None,
                label: "A".into(),
                position: points[1],
                color: 0,
                x: Some(Axis::new(ids[0], Range::linear(0., total))),
                y: None,
            },
            Handle {
                auxiliary: None,
                label: "D".into(),
                position: points[2],
                color: 0,
                x: Some(Axis::new(ids[1], Range::linear(0., total))),
                y: Some(Axis::new(ids[2], Range::linear(0., 1.))),
            },
            Handle {
                auxiliary: None,
                label: "S".into(),
                position: points[3],
                color: 0,
                x: None,
                y: Some(Axis::new(ids[2], Range::linear(0., 1.))),
            },
            Handle {
                auxiliary: None,
                label: "R".into(),
                position: points[4],
                color: 0,
                x: Some(Axis::new(ids[3], Range::linear(0., total))),
                y: None,
            },
        ]
    }
    pub fn points(self, [a, d, s, r]: [f64; 4]) -> Vec<(f32, f32)> {
        [
            (0., 0.),
            (a, 1.),
            (a + d, s),
            (a + d + self.hold, s),
            (a + d + self.hold + r, 0.),
        ]
        .map(|(x, y)| ((x / self.end) as f32, (1. - y) as f32))
        .to_vec()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/plugin/plot/envelope/geometry.rs"]
mod tests;
