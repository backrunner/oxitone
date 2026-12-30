//! Keep the reader's place across DAW changes and tab switches without retaining whole buffers.
use super::sync::byte_edit;
use gpui::*;
use gpui_component::input::EditorState;
use std::ops::Range;

pub(super) struct Position {
    selections: Vec<(Range<usize>, bool)>,
    scroll: Point<Pixels>,
}

impl Position {
    pub fn capture(state: &EditorState) -> Self {
        Self {
            selections: state.selections(),
            scroll: state.scroll_offset(),
        }
    }

    pub fn restore(self, state: &mut EditorState, cx: &mut Context<EditorState>) {
        state.set_selections(self.selections, cx);
        state.set_scroll_offset(self.scroll, cx);
    }

    fn adjust(&mut self, change: &Range<usize>, replacement: &str) {
        let translate = |offset: usize| {
            if offset >= change.end {
                offset - change.len() + replacement.len()
            } else if offset <= change.start {
                offset
            } else {
                // A selection inside a rewritten expression can land inside a multibyte character.
                let relative = (offset - change.start).min(replacement.len());
                change.start + replacement.floor_char_boundary(relative)
            }
        };
        for (range, _) in &mut self.selections {
            *range = translate(range.start)..translate(range.end);
        }
    }
}

pub(super) fn apply_document_text(
    input: &Entity<EditorState>,
    local: &str,
    remote: &str,
    window: &mut Window,
    cx: &mut App,
) {
    let Some((range, text)) = byte_edit(local, remote) else {
        return;
    };
    input.update(cx, |state, cx| {
        let mut position = Position::capture(state);
        position.adjust(&range, text);
        // Use a single programmatic edit. Keystroke handling can auto-pair delimiters
        // or skip over an existing closer and send different text back to the DAW.
        state.set_selected_range(range, cx);
        state.replace(text.to_owned(), window, cx);
        position.restore(state, cx);
    });
}

#[cfg(test)]
#[path = "../../../tests/unit/document/code/position.rs"]
mod tests;
