//! Musical gesture math is independent of GPUI and the document transport.
use crate::{document::wire::SourceNote, piano::layout::Snap};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteAction {
    Move,
    Resize,
    Velocity,
    Insert,
    InsertResize,
    Duplicate,
    Paint,
    Erase,
}

pub fn transform(
    notes: &[SourceNote],
    action: NoteAction,
    beats: f64,
    pitches: i32,
    snap: Snap,
) -> Vec<SourceNote> {
    let mut shift = snap.round(beats);
    let mut transpose = pitches;
    if matches!(
        action,
        NoteAction::Move | NoteAction::Duplicate | NoteAction::Insert
    ) {
        let first = notes.iter().map(|n| n.start).fold(f64::INFINITY, f64::min);
        shift = shift.max(-first);
        let low = notes.iter().map(|n| n.pitch).min().unwrap_or(0) as i32;
        let high = notes.iter().map(|n| n.pitch).max().unwrap_or(127) as i32;
        transpose = transpose.clamp(-low, 127 - high);
    }
    if action == NoteAction::Resize {
        let shortest = notes
            .iter()
            .map(|n| n.duration)
            .fold(f64::INFINITY, f64::min);
        shift = shift.max(snap.step().min(0.0625) - shortest);
    }
    notes
        .iter()
        .map(|note| {
            let mut next = note.clone();
            match action {
                NoteAction::Move | NoteAction::Duplicate | NoteAction::Insert => {
                    next.start += shift;
                    next.pitch = (i32::from(next.pitch) + transpose) as u8;
                }
                NoteAction::Resize | NoteAction::InsertResize => {
                    next.duration = (next.duration + shift).max(snap.step().min(0.0625))
                }
                NoteAction::Velocity | NoteAction::Paint | NoteAction::Erase => {}
            }
            next
        })
        .collect()
}

pub fn clamp_start_delta(notes: &[SourceNote], beats: f64, snap: Snap) -> f64 {
    let first = notes.iter().map(|n| n.start).fold(f64::INFINITY, f64::min);
    snap.round(beats).max(-first)
}

#[cfg(test)]
#[path = "../../../tests/unit/piano/notes/transform.rs"]
mod tests;
