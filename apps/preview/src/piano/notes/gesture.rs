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
mod tests {
    use super::set_patch;
    use crate::document::wire::SourceNote;
    use serde_json::json;

    fn tagged() -> SourceNote {
        SourceNote {
            pitch: 60,
            start: 1.,
            duration: 0.5,
            velocity: 0.8,
            off_velocity: Some(0.3),
            chance: Some(0.5),
            voice: Some(1),
            tags: Some(vec!["accent".into()]),
        }
    }

    #[test]
    fn copies_keep_attributes_and_sets_omit_unchanged_ones() {
        let before = tagged();
        assert_eq!(
            json!({ "insert": before }),
            json!({ "insert": {
                "pitch": 60, "start": 1.0, "duration": 0.5, "velocity": 0.8,
                "offVelocity": 0.3, "chance": 0.5, "voice": 1, "tags": ["accent"]
            }})
        );
        let moved = SourceNote {
            start: 2.,
            ..before.clone()
        };
        assert_eq!(
            set_patch(&before, &moved),
            json!({ "pitch": 60, "start": 2.0, "duration": 0.5, "velocity": 0.8 })
        );
        let retagged = SourceNote {
            tags: None,
            ..before.clone()
        };
        assert_eq!(
            set_patch(&before, &retagged)["tags"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn plain_notes_serialize_without_optional_fields() {
        let note = SourceNote {
            pitch: 64,
            start: 0.,
            duration: 1.,
            velocity: 0.7,
            ..Default::default()
        };
        assert_eq!(
            json!(note),
            json!({ "pitch": 64, "start": 0.0, "duration": 1.0, "velocity": 0.7 })
        );
        let parsed: SourceNote = serde_json::from_value(json!({
            "pitch": 64, "start": 0, "duration": 1, "velocity": 0.7, "voice": 2
        }))
        .unwrap();
        assert_eq!(parsed.voice, Some(2));
    }
}
