//! Routed MIDI 1.0 lower-zone expression. A separate lane owns score notes.
use super::{arpeggiator::Key, WavetableSynthInstance};
use oxitone_core::OxitoneError;
use oxitone_graph::midi::{MidiEvent, MidiMessage, MAX_MIDI_EVENTS};

pub const SCORE: u8 = 16;

#[derive(Default, Copy, Clone)]
pub struct Expression {
    pub pressure: f32,
    pub slide: f32,
    pub bend: f32,
    pub semitones: f64,
}

pub struct Midi {
    pub events: Vec<MidiEvent>,
    pub cursor: usize,
    channels: [Expression; 16],
}
impl Midi {
    pub fn new() -> Self {
        Self {
            events: Vec::with_capacity(MAX_MIDI_EVENTS),
            cursor: 0,
            channels: Default::default(),
        }
    }
    pub fn reset(&mut self) {
        self.clear();
        self.channels.fill(Expression::default());
    }
    pub fn clear(&mut self) {
        self.cursor = 0;
        self.events.clear();
    }
    pub fn stage(
        &mut self,
        events: &[MidiEvent],
        payload: &[u8],
        frames: usize,
    ) -> Result<(), OxitoneError> {
        if events.len() > MAX_MIDI_EVENTS - self.events.len()
            || events.iter().any(|e| !e.valid(frames, payload))
        {
            return Err(OxitoneError::new("RealtimeFault", String::new()));
        }
        for e in events {
            if matches!(e.message, MidiMessage::Channel(_)) {
                let i = self
                    .events
                    .partition_point(|a| a.frame_offset <= e.frame_offset);
                self.events.insert(i, *e);
            }
        }
        Ok(())
    }

    pub fn get(&self, channel: u8) -> Expression {
        if channel == SCORE {
            return Expression::default();
        }
        let mut e = self.channels[channel as usize];
        if channel != 0 {
            let global = self.channels[0];
            e.semitones += global.semitones;
            e.pressure = (e.pressure + global.pressure).min(1.);
            e.slide = (e.slide + global.slide).clamp(0., 1.);
            e.bend = (e.bend + global.bend).clamp(-1., 1.);
        }
        e
    }
}

impl WavetableSynthInstance {
    pub(super) fn emit(&mut self, key: Key) {
        self.input_channel = key.channel;
        if key.velocity > 0. {
            self.note_on(key.note, key.velocity);
        } else {
            self.note_off(key.note);
        }
        self.input_channel = SCORE;
    }

    pub(super) fn midi_step(&mut self, frame: usize, end: usize) -> usize {
        while let Some(&event) = self.midi.events.get(self.midi.cursor) {
            if event.frame_offset as usize > frame {
                return end.min(event.frame_offset as usize);
            }
            self.midi.cursor += 1;
            let MidiMessage::Channel([status, a, b]) = event.message else {
                continue;
            };
            let channel = status & 15;
            let data = &mut self.midi.channels[channel as usize];
            let kind = status & 0xf0;
            match kind {
                0x80 | 0x90 => {
                    self.input(Key {
                        note: a,
                        channel,
                        velocity: if kind == 0x90 { b as f32 / 127. } else { 0. },
                    });
                    continue;
                }
                0xa0 => {}
                0xd0 => data.pressure = a as f32 / 127.,
                0xb0 if a == 74 => data.slide = b as f32 / 127.,
                0xb0 if a == 121 => {
                    if channel == 0 {
                        self.midi.channels.fill(Expression::default());
                    } else {
                        *data = Expression::default();
                    }
                }
                0xb0 if a == 123 || a == 120 => {
                    let channels = if channel == 0 {
                        0..16
                    } else {
                        channel..channel + 1
                    };
                    for ch in channels.clone() {
                        for note in 0..128 {
                            self.input(Key {
                                note,
                                channel: ch,
                                velocity: 0.,
                            });
                        }
                    }
                    if a == 120 {
                        for i in 0..self.pool.capacity() {
                            if self.pool.slot(i).is_active() {
                                let v_ch = self.pool.slot(i).voice.channel;
                                if v_ch != SCORE && channels.contains(&v_ch) {
                                    self.pool.slot_mut(i).voice.clear_declick();
                                    self.pool.slot_mut(i).voice.amp.reset();
                                    self.pool.release(i);
                                    if self.mono_slot == Some(i) {
                                        self.mono_slot = None;
                                    }
                                }
                            }
                        }
                    }
                    continue;
                }
                0xe0 => {
                    let bend = (a as i32 + b as i32 * 128) - 8192;
                    data.bend = bend as f32 / if bend >= 0 { 8191. } else { 8192. };
                    data.semitones = data.bend as f64
                        * if channel == 0 {
                            2.
                        } else {
                            self.config.performance.bend_range.unwrap_or(48.)
                        };
                }
                _ => continue,
            }
            for i in 0..self.pool.capacity() {
                if !self.pool.slot(i).is_active() {
                    continue;
                }
                let v = &mut self.pool.slot_mut(i).voice;
                if v.channel == SCORE || (channel != 0 && channel != v.channel) {
                    continue;
                }
                if kind == 0xa0 {
                    if v.note != a || v.channel != channel {
                        continue;
                    }
                    v.poly_pressure = Some(b as f32 / 127.);
                } else if kind == 0xb0 && a == 121 {
                    v.poly_pressure = None;
                }
                v.expression = self.midi.get(v.channel);
                v.invalidate_control();
            }
        }
        end
    }
}
