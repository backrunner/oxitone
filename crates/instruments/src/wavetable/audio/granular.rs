//! Two overlapping grains that replay a looped recording at the played pitch while their
//! starting points scan through it.
use super::wrap_unit_f64;
use oxitone_dsp::periodic::PeriodicSource;

pub struct Granular {
    source: PeriodicSource,
    /// Recorded samples per cycle of the root pitch.
    period: f64,
    /// Grain length in seconds.
    duration: f64,
    /// Scan speed in loops per second.
    speed: f64,
}

#[derive(Default, Clone)]
pub struct Heads {
    anchors: [f64; 2],
    window: f64,
    level: usize,
    started: bool,
}

impl Granular {
    pub fn new(pcm: &[f64], period: f64, duration: f64, speed: f64) -> Self {
        Self {
            source: PeriodicSource::new(pcm),
            period,
            duration,
            speed,
        }
    }

    /// One sample at scan position `position`, which the caller moves at the scan speed.
    /// `phase` is the start phase within one cycle of the root pitch.
    #[inline]
    pub fn sample(
        &self,
        heads: &mut Heads,
        phase: f64,
        position: f64,
        inc: f64,
        rate: f64,
        pm: f64,
    ) -> f32 {
        let step = inc * self.period;
        let Some(level) = self.source.select(step, heads.level) else {
            return 0.;
        };
        heads.level = level;
        let increment = step / self.source.length();
        let period = self.period / self.source.length();
        let dt = 1. / (self.duration * rate);
        let previous = heads.anchors;
        let mut sum = 0.;
        for (j, anchor) in heads.anchors.iter_mut().enumerate() {
            let age = (heads.window + 0.5 * j as f64).fract();
            if age < dt || !heads.started {
                // Choose the equivalent pitch phase nearest the new grain's
                // scan position. Opposite phases would cancel at mid-fade.
                let target = position + (0.5 - age) * (self.speed * self.duration - increment / dt);
                let reference = if heads.started {
                    previous[1 - j]
                } else {
                    position + phase * period
                };
                *anchor = reference + ((target - reference) / period).round() * period;
            }
            let window = crate::fast_sin_unit(0.5 * age);
            sum += window * window * self.source.read(level, *anchor + pm * period);
            *anchor = wrap_unit_f64(*anchor + increment);
        }
        heads.started = true;
        heads.window = (heads.window + dt).fract();
        sum
    }
}
