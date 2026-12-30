//! Submit a note gesture and restore its selection after the accepted source arrives.
use crate::{
    app::preview::Preview,
    document::wire::{DocumentOperation, SourceNote, SourceOutput},
    piano::notes::gesture::{NoteChange, NoteGesture},
    piano::notes::transform::NoteAction,
};
use std::collections::{BTreeSet, HashMap, VecDeque};

/// Musical values are revision-local lookup keys; equal duplicates consume distinct outputs.
pub fn selection_indices(outputs: &[SourceOutput], changes: &[NoteChange]) -> BTreeSet<usize> {
    let key = |note: &SourceNote| {
        let bits = |v: f64| if v == 0. { 0 } else { v.to_bits() };
        (
            note.pitch,
            bits(note.start),
            bits(note.duration),
            bits(note.velocity),
        )
    };
    let mut available: HashMap<_, VecDeque<_>> = HashMap::new();
    for (index, output) in outputs.iter().enumerate() {
        available
            .entry(key(&output.note))
            .or_default()
            .push_back(index);
    }
    changes
        .iter()
        .filter_map(|change| available.get_mut(&key(&change.after))?.pop_front())
        .collect()
}

impl Preview {
    pub fn finish_note(&mut self) {
        self.document.notes.marquee = None;
        let Some(gesture) = self.document.gesture.take() else {
            return;
        };
        let edits = gesture.edits();
        if edits.is_empty() {
            return;
        }
        if gesture.action != NoteAction::Velocity {
            // A click, brush or erase can change the fit range without ever receiving
            // a mouse-move event. Anchor the rows before the accepted graph arrives.
            if let Some(layout) = self.piano_layout() {
                self.piano.set_offset((layout.scroll_x, layout.scroll_y));
            }
            if let Some(change) = gesture.changes.first() {
                self.piano.note_length = change.after.duration;
            }
        }
        let source = self
            .pattern_site()
            .map(|s| s.outputs.iter().map(|o| o.note.clone()).collect())
            .unwrap_or_default();
        let pattern = self.pattern_site().map(|s| s.pattern_id.clone());
        self.document_request(DocumentOperation::Notes {
            site: gesture.site.clone(),
            placement: gesture.placement.clone(),
            edits,
        });
        if self.document.pending.is_some() {
            self.document.pending_notes = Some(gesture);
            self.document.pending_note_source = source;
            self.document.pending_note_pattern = pattern;
        }
    }

    pub fn restore_note_selection(&mut self, gesture: &NoteGesture) {
        if !gesture.select_after {
            return;
        }
        if gesture.action == NoteAction::Erase {
            self.document.notes.clear();
            return;
        }
        if gesture.placement.is_some() && gesture.placement != self.selected_clip {
            return;
        }
        let Some(site) = self.pattern_site() else {
            return;
        };
        // Select acknowledged values; source handles and output order may change.
        let indices = selection_indices(&site.outputs, &gesture.changes);
        let handle = site.handle.clone();
        self.document.notes.select(handle, indices);
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/piano/notes/commit.rs"]
mod tests;
