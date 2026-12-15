//! A chord clock in host frames, independent of oversampling and segment length.
use super::WavetableSynthInstance;
use serde::Deserialize;

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Order {
    Up,
    Down,
    Bounce,
    Played,
    Root,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct Step {
    semitones: i16,
    velocity: f32,
    gate: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Pattern {
    order: Order,
    step_beats: f64,
    octaves: Option<u8>,
    steps: Option<Vec<Step>>,
}

impl Pattern {
    pub fn valid(&self) -> bool {
        (1. / 64.0..=16.).contains(&self.step_beats)
            && (1..=4).contains(&self.octaves.unwrap_or(1))
            && self.steps.as_ref().is_none_or(|steps| {
                (1..=64).contains(&steps.len())
                    && steps.iter().all(|s| {
                        (-48..=48).contains(&s.semitones)
                            && (0.01..=1.).contains(&s.gate)
                            && (0.0..=1.).contains(&s.velocity)
                    })
            })
    }
}

#[derive(Clone, Copy, Default)]
pub struct Key {
    pub note: u8,
    pub velocity: f32,
    pub channel: u8,
}

#[derive(Default)]
pub struct Clock {
    keys: [Key; 32],
    count: usize,
    playing: Option<Key>,
    phase: f64,
    gate: f64,
    index: usize,
}

impl Clock {
    pub fn pending(&self) -> bool {
        self.count > 0
    }
    fn trigger(&mut self, p: &Pattern) -> Option<Key> {
        let mut len = self.count * p.octaves.unwrap_or(1) as usize;
        if p.order == Order::Root {
            len = 1;
        }
        let i = self.index % len;
        let selected = match p.order {
            Order::Down => len - 1 - i,
            Order::Bounce if len > 1 => {
                let period = 2 * len - 2;
                let pos = self.index % period;
                pos.min(period - pos)
            }
            _ => i,
        };
        let step = p.steps.as_ref().map_or(
            Step {
                semitones: 0,
                velocity: 1.,
                gate: 0.8,
            },
            |s| s[self.index % s.len()],
        );
        let mut key = self.keys[selected % self.count];
        self.gate = step.gate;
        self.index = self.index.wrapping_add(1);
        let note = key.note as i16 + step.semitones + (selected / self.count) as i16 * 12;
        key.velocity *= step.velocity;
        if !(0..=127).contains(&note) || key.velocity == 0. {
            return None;
        }
        key.note = note as u8;
        self.playing = Some(key);
        Some(key)
    }
}

impl WavetableSynthInstance {
    pub(super) fn input(&mut self, key: Key) {
        let Some(p) = &self.config.performance.arp else {
            self.emit(key);
            return;
        };
        let c = &mut self.arp;
        if let Some(i) = c.keys[..c.count]
            .iter()
            .position(|k| k.note == key.note && k.channel == key.channel)
        {
            c.keys.copy_within(i + 1..c.count, i);
            c.count -= 1;
        }
        if key.velocity > 0. && c.count < c.keys.len() {
            let i = if p.order == Order::Played {
                c.count
            } else {
                c.keys[..c.count].partition_point(|k| k.note <= key.note)
            };
            c.keys.copy_within(i..c.count, i + 1);
            c.keys[i] = key;
            c.count += 1;
        }
        if c.count == 0 {
            let off = c.playing.take();
            *c = Clock::default();
            if let Some(key) = off {
                self.emit(Key {
                    velocity: 0.,
                    ..key
                });
            }
        }
    }

    /// Consume the next interval up to a gate or step edge. Keep fractional
    /// overshoot to avoid accumulating one rounding error per step.
    pub(super) fn next_span(&mut self, frames: usize, bpm: f64) -> usize {
        if !self.arp.pending() {
            return frames;
        }
        let c = &mut self.arp;
        let p = self.config.performance.arp.as_ref().unwrap();
        let increment = bpm * self.config.factor as f64 / (60. * self.sample_rate * p.step_beats);
        let off = if c.phase + 1e-10 >= c.gate {
            c.playing.take()
        } else {
            None
        };
        let on = if c.index == 0 || c.phase + 1e-10 >= 1. {
            if c.index > 0 {
                c.phase = (c.phase - 1.).max(0.);
            }
            c.trigger(p)
        } else {
            None
        };
        let edge = if c.playing.is_some() { c.gate } else { 1. };
        let span = (((edge - c.phase) / increment - 1e-9).ceil() as usize).clamp(1, frames);
        c.phase += increment * span as f64;
        if let Some(key) = off {
            self.emit(Key {
                velocity: 0.,
                ..key
            });
        }
        if let Some(key) = on {
            self.emit(key);
        }
        span
    }
}
