//! Swing-aware note dispatch (03-audio-runtime-spec.md §Channel swing). The
//! scheduler is compiled with swing 0; at dispatch time every note event's
//! beat is reconstructed from its frame, tested against the 1/16-grid,
//! and shifted by `swing × 0.125` beat using the channel's *current* swing.
//! Simulated per-channel active/shift arrays track same-block `NoteOn`→`NoteOff`
//! pairs and clamp any swung `NoteOff` against a subsequent `NoteOn` of the
//! same pitch so swung notes never drop or invert note-offs.

use oxitone_graph::compile::RenderPlan;
use oxitone_graph::{NoteEvent, NoteEventKind};
use oxitone_transport::event::{EventPayload, ScheduledEvent};

use crate::channel::ChannelNode;

/// Beat-grid snap for reconstruction (power of two: exact in binary FP).
const SNAP: f64 = 2048.0;

#[derive(Clone, Copy)]
struct Candidate {
    abs_frame: i64,
    idx: usize,
    ch: usize,
    pitch: u8,
    is_on: bool,
}

/// Reconstruct the authored beat of an unswung event frame.
fn reconstruct_beat(plan: &RenderPlan, frame: u64) -> f64 {
    let beat = plan.tempo.frame_to_beat(frame).to_f64();
    (beat * SNAP).round() / SNAP
}

/// Whether a beat sits on an odd 1/16-grid position (the swingable beats).
fn on_weak_grid(beat: f64) -> bool {
    let grid = (beat * 4.0).round();
    (beat * 4.0 - grid).abs() < 1e-6 && (grid as i64) % 2 != 0
}

/// Swing shift in frames for one event.
fn shift_frames(plan: &RenderPlan, event: &ScheduledEvent, swing: f64) -> i64 {
    if swing <= 0.0 {
        return 0;
    }
    let beat = reconstruct_beat(plan, event.frame);
    if !on_weak_grid(beat) {
        return 0;
    }
    let shifted = plan.tempo.beat_to_frame(
        oxitone_core::Beat::from_f64(beat + swing * 0.125).unwrap_or(oxitone_core::Beat::ZERO),
    );
    shifted as i64 - event.frame as i64
}

/// Maximum forward shift in frames: `0.125` beat at the lowest BPM (20).
fn lookback_frames(sample_rate: u32) -> u64 {
    (0.125 * 60.0 / 20.0 * f64::from(sample_rate)).ceil() as u64
}

/// Per-graph dispatch state (preallocated scratch).
pub struct Dispatcher {
    lookback: u64,
    candidates: Vec<Candidate>,
    staged: Vec<(u64, usize)>,
    sim_active: Vec<[bool; 128]>,
    sim_shift: Vec<[i64; 128]>,
}

impl Dispatcher {
    pub fn new(sample_rate: u32, event_capacity: usize, channel_count: usize) -> Self {
        Self {
            lookback: lookback_frames(sample_rate),
            candidates: Vec::with_capacity(event_capacity),
            staged: Vec::with_capacity(event_capacity),
            sim_active: vec![[false; 128]; channel_count],
            sim_shift: vec![[0; 128]; channel_count],
        }
    }

    /// Fill each channel's `notes` staging with the block's events.
    /// `swing_at(channel_index, beat)` yields the effective swing.
    pub fn dispatch(
        &mut self,
        plan: &RenderPlan,
        channels: &mut [ChannelNode],
        channel_index: &std::collections::BTreeMap<String, usize>,
        frame_start: u64,
        frame_end: u64,
        swing_at: impl FnMut(usize, f64) -> f64,
    ) {
        self.dispatch_observed(
            plan,
            channels,
            channel_index,
            frame_start,
            frame_end,
            swing_at,
            |_, _| {},
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn dispatch_observed(
        &mut self,
        plan: &RenderPlan,
        channels: &mut [ChannelNode],
        channel_index: &std::collections::BTreeMap<String, usize>,
        frame_start: u64,
        frame_end: u64,
        mut swing_at: impl FnMut(usize, f64) -> f64,
        mut observe: impl FnMut(u64, &ScheduledEvent),
    ) {
        if !plan.has_swing {
            for event in plan.scheduler.events_in_range(frame_start, frame_end) {
                observe(event.frame, event);
                Self::deliver(
                    channels,
                    channel_index,
                    event,
                    event.frame,
                    frame_start,
                    0,
                    false,
                );
            }
            return;
        }
        let query_start = frame_start.saturating_sub(self.lookback);
        let ranged = plan.scheduler.events_in_range(query_start, frame_end);
        for (ch, node) in channels.iter().enumerate() {
            self.sim_active[ch] = node.note_active;
            self.sim_shift[ch] = node.note_shift;
        }
        self.candidates.clear();
        self.staged.clear();
        for (idx, event) in ranged.iter().enumerate() {
            let Some(&ch) = channel_index.get(event.channel_id.as_str()) else {
                continue;
            };
            let beat = reconstruct_beat(plan, event.frame);
            let swing = swing_at(ch, beat).clamp(0.0, 1.0);
            match event.payload {
                EventPayload::NoteOn { pitch, .. } => {
                    let shift = shift_frames(plan, event, swing);
                    let abs = event.frame as i64 + shift;
                    for prev in self.candidates.iter_mut().rev() {
                        if prev.ch == ch && prev.pitch == pitch {
                            if !prev.is_on && prev.abs_frame > abs {
                                prev.abs_frame = abs;
                            } else if prev.is_on {
                                break;
                            }
                        }
                    }
                    self.sim_active[ch][pitch as usize] = true;
                    self.sim_shift[ch][pitch as usize] = shift;
                    self.candidates.push(Candidate {
                        abs_frame: abs,
                        idx,
                        ch,
                        pitch,
                        is_on: true,
                    });
                }
                EventPayload::NoteOff { pitch, .. } => {
                    let p = pitch as usize;
                    let shift = if self.sim_active[ch][p] {
                        self.sim_shift[ch][p]
                    } else {
                        0
                    };
                    self.sim_active[ch][p] = false;
                    self.sim_shift[ch][p] = 0;
                    self.candidates.push(Candidate {
                        abs_frame: event.frame as i64 + shift,
                        idx,
                        ch,
                        pitch,
                        is_on: false,
                    });
                }
            };
        }
        for c in &self.candidates {
            if c.abs_frame >= frame_start as i64 && (c.abs_frame as u64) < frame_end {
                self.staged.push((c.abs_frame as u64, c.idx));
            }
        }
        let events = ranged;
        self.staged.sort_unstable_by(|&(fa, ia), &(fb, ib)| {
            (fa, events[ia].priority, events[ia].sequence).cmp(&(
                fb,
                events[ib].priority,
                events[ib].sequence,
            ))
        });
        for &(absolute, idx) in &self.staged {
            let event = &events[idx];
            observe(absolute, event);
            let shift = absolute as i64 - event.frame as i64;
            Self::deliver(
                channels,
                channel_index,
                event,
                absolute,
                frame_start,
                shift,
                true,
            );
        }
    }

    fn deliver(
        channels: &mut [ChannelNode],
        channel_index: &std::collections::BTreeMap<String, usize>,
        event: &ScheduledEvent,
        absolute: u64,
        frame_start: u64,
        shift: i64,
        record: bool,
    ) {
        let Some(&ch) = channel_index.get(event.channel_id.as_str()) else {
            return;
        };
        let offset = absolute.saturating_sub(frame_start) as u32;
        let node = &mut channels[ch];
        match event.payload {
            EventPayload::NoteOn { pitch, velocity } => {
                if record {
                    node.note_active[pitch as usize] = true;
                    node.note_shift[pitch as usize] = shift;
                }
                node.notes.push(NoteEvent {
                    frame_offset: offset,
                    kind: NoteEventKind::NoteOn,
                    pitch,
                    velocity: velocity as f32,
                    event_token: event.sequence + 1,
                });
            }
            EventPayload::NoteOff { pitch, velocity } => {
                if record {
                    node.note_active[pitch as usize] = false;
                    node.note_shift[pitch as usize] = 0;
                }
                node.notes.push(NoteEvent {
                    frame_offset: offset,
                    kind: NoteEventKind::NoteOff,
                    pitch,
                    velocity: velocity as f32,
                    event_token: event.sequence + 1,
                });
            }
        }
    }
}
