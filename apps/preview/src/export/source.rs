//! The last playable graph can outlive a bad or still-building draft.
//! It stays audible for editing, but must not become a new export.
use super::track::ExportTrack;
use crate::{
    app::preview::Preview,
    ui::{loading, tokens::font},
};
use gpui::{prelude::*, *};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    Ready,
    Checking,
    Blocked(&'static str),
}

impl Preview {
    pub(crate) fn export_source_status(&self) -> Source {
        let Some(doc) = &self.document.view else {
            return if self.project.is_some() && self.diagnostic.is_none() {
                Source::Ready
            } else {
                Source::Blocked("Reload the project before exporting audio.")
            };
        };
        if doc.status == "closed" {
            return Source::Blocked("Reopen the project to reconnect before exporting.");
        }
        if self.code.conflict.is_some() || doc.status == "conflict" || !doc.conflicts.is_empty() {
            return Source::Blocked("Resolve the source conflict before exporting.");
        }
        if self.document.pending.is_some()
            || self.code_commands_pending()
            || self.code.request.is_some()
            || doc.saving
            || doc.status == "building"
        {
            return Source::Checking;
        }
        if doc.status == "invalid" || self.code.dirty {
            return Source::Blocked("Fix the current draft before exporting audio.");
        }
        if self.document_ready() {
            Source::Ready
        } else if self.active_diagnostic().is_some() {
            Source::Blocked("The audio engine could not load this revision.")
        } else {
            Source::Checking
        }
    }

    fn submit_export_source(&mut self, cx: &mut Context<Self>) {
        if self.document.view.is_some() {
            self.refresh_code_dirty(cx);
            if self.code.dirty {
                self.flush_code(cx);
            }
        }
    }

    pub(crate) fn open_export(&mut self, cx: &mut Context<Self>) {
        self.begin_export(None, cx);
    }

    pub(crate) fn open_track_export(&mut self, track: ExportTrack, cx: &mut Context<Self>) {
        self.begin_export(Some(track), cx);
    }

    fn begin_export(&mut self, track: Option<ExportTrack>, cx: &mut Context<Self>) {
        if self.document.export.open || self.document.export.running {
            return;
        }
        self.document.export.track = track;
        self.submit_export_source(cx);
        self.document.export.open = true;
        self.document.export.waiting_for_source = true;
        self.sync_export_source();
    }

    /// Read the sample rate and title from the accepted edit, even when the
    /// shortcut arrived before its input event had been delivered.
    pub(super) fn sync_export_source(&mut self) -> Source {
        let status = self.export_source_status();
        if self.document.export.waiting_for_source && status == Source::Ready {
            let location = self.archive_location();
            self.document.export.open_for(
                self.project.as_deref(),
                location.as_ref().map(|(path, _)| path.as_path()),
            );
            self.document.export.waiting_for_source = false;
        }
        status
    }

    pub(super) fn prepare_export(&mut self, cx: &mut Context<Self>) -> bool {
        self.submit_export_source(cx);
        let ready = self.sync_export_source() == Source::Ready;
        if !ready {
            self.document.export.finish_path_edit();
            cx.notify();
        }
        ready
    }
}

pub(super) fn message(this: &Preview, status: Source, cx: &Context<Preview>) -> Div {
    let t = this.theme;
    let body = div().p_5().flex().flex_col().items_center().gap_4();
    match status {
        Source::Checking => body.child(loading::view(
            t,
            "Checking edits".into(),
            "Waiting for the latest project revision…",
            cx,
        )),
        Source::Blocked(reason) => body
            .child(
                div()
                    .text_size(px(font::TITLE))
                    .text_color(rgb(t.text))
                    .child(reason),
            )
            .when(
                this.document
                    .view
                    .as_ref()
                    .is_some_and(|v| v.status != "closed"),
                |d| {
                    d.child(
                        t.primary("export-review-source", "Review in Code")
                            .on_click(cx.listener(|this, _, w, cx| {
                                this.document.export.open = false;
                                this.document.export.finish_path_edit();
                                this.document.show_code = true;
                                this.code.focus_pending = true;
                                this.show_code_error(w, cx);
                                cx.notify();
                            })),
                    )
                },
            ),
        Source::Ready => body,
    }
}
