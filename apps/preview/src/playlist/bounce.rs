//! Bounce in place: the document service renders the Track and swaps it for its audio in one edit.
use super::{header_action, lane::ROW};
use crate::{app::preview::Preview, document::wire::DocumentOperation, ui::icons::Icon};
use gpui::{prelude::*, *};
use oxitone_core::wire::TrackSpec;

/// The accepted revision that adds the audio Track, and its row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounce {
    revision: u64,
    row: usize,
}

pub(crate) fn header_button(
    this: &Preview,
    track: &TrackSpec,
    cx: &Context<Preview>,
) -> impl IntoElement {
    let id = track.id.clone();
    header_action::button(
        this,
        format!("track-bounce-{id}"),
        Icon::Wave,
        "Bounce in place",
    )
    .on_click(cx.listener(move |this, _, window, cx| {
        this.workspace_focus.focus(window, cx);
        this.bounce_track(&id);
        cx.stop_propagation();
        cx.notify();
    }))
}

impl Preview {
    pub(crate) fn bounce_track(&mut self, id: &str) {
        if !self.document_ready() {
            return;
        }
        let Some((revision, order)) = self
            .document
            .view
            .as_ref()
            .and_then(|view| Some((view.revision, view.arrangement_order.as_ref()?)))
        else {
            return;
        };
        let Some(track) = order.tracks.iter().position(|track| track == id) else {
            return;
        };
        let bounce = Bounce {
            revision: revision + 1,
            row: order.tracks.len(),
        };
        self.document_request(DocumentOperation::BounceTrack { track });
        if self.document.pending.is_some() {
            self.document.playlist.bounce = Some(bounce);
        }
    }

    /// New Tracks join at the end, often below the visible rows of a large project.
    pub(crate) fn reveal_bounce(&mut self) {
        let Some(bounce) = self.document.playlist.bounce.take() else {
            return;
        };
        let accepted = self.document.view.as_ref().is_some_and(|view| {
            view.revision == bounce.revision
                && view
                    .arrangement_order
                    .as_ref()
                    .is_some_and(|order| order.tracks.len() == bounce.row + 1)
        });
        if accepted {
            let scroll = &self.workspace.arrangement;
            let (offset, height) = (scroll.offset(), scroll.bounds().size.height);
            let y = reveal(f32::from(offset.y), f32::from(height), bounce.row);
            scroll.set_offset(point(offset.x, px(y)));
        }
    }
}

/// The smallest scroll that shows a whole row. Offsets are zero or negative.
fn reveal(offset: f32, height: f32, row: usize) -> f32 {
    let top = row as f32 * ROW;
    offset.min(height - top - ROW).max(-top).min(0.)
}

#[cfg(test)]
#[path = "../../tests/unit/playlist/bounce.rs"]
mod tests;
