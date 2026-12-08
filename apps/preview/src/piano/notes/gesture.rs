//! Local note preview and its single semantic transaction payload.
use crate::{document::wire::SourceNote, piano::notes::transform::NoteAction};
use gpui::*;
use serde_json::{json, Value};
#[derive(Clone)]
pub struct NoteChange {
    pub index: Option<usize>,
    pub before: SourceNote,
    pub after: SourceNote,
    pub selector: Value,
}
#[derive(Clone)]
pub struct NoteGesture {
    pub site: String,
    pub placement: Option<String>,
    pub changes: Vec<NoteChange>,
    pub action: NoteAction,
    pub select_after: bool,
    pub pointer: Point<Pixels>,
    pub scroll: (f32, f32),
}
impl NoteGesture {
    pub fn edits(&self) -> Vec<Value> {
        self.changes.iter().filter_map(|change| {
                if self.action == NoteAction::Erase {
                    Some(json!({ "select": change.selector, "expect": change.before, "remove": true }))
                } else if self.action == NoteAction::Duplicate && change.before == change.after {
                    None
                } else if matches!(self.action, NoteAction::Insert | NoteAction::InsertResize | NoteAction::Duplicate | NoteAction::Paint) {
                Some(json!({ "insert": change.after }))
            } else if change.before != change.after {
                Some(json!({ "select": change.selector, "expect": change.before, "set": set_patch(&change.before, &change.after) }))
            } else { None }
        }).collect()
    }
}

/// `set` patch for an existing note: musical position and velocity always, optional
/// attributes only when they changed, so edits never restate untouched source fields.
pub fn set_patch(before: &SourceNote, after: &SourceNote) -> Value {
    let mut patch = SourceNote {
        off_velocity: None,
        chance: None,
        voice: None,
        tags: None,
        ..after.clone()
    };
    if after.off_velocity != before.off_velocity {
        patch.off_velocity = after.off_velocity;
    }
    if after.chance != before.chance {
        patch.chance = after.chance;
    }
    if after.voice != before.voice {
        patch.voice = after.voice;
    }
    if after.tags != before.tags {
        patch.tags = after.tags.clone();
    }
    json!(patch)
}

#[cfg(test)]
#[path = "../../../tests/unit/piano/notes/gesture.rs"]
mod tests;
