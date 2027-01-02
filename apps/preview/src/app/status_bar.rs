//! Quiet summary with explicit disclosure for engine and document diagnostics.
use crate::app::preview::Preview;
use crate::ui::notice::{diagnostic_tone, Tone};
use crate::ui::tokens::{font, radius};
use gpui::{prelude::*, *};

impl Preview {
    /// Document/session state shown in the status bar and the session popover.
    pub(crate) fn document_state(&self) -> (&'static str, u32) {
        let t = self.theme;
        let view = self.document.view.as_ref();
        if self.code.conflict.is_some() || view.is_some_and(|v| !v.conflicts.is_empty()) {
            ("Conflict", t.danger)
        } else if view.is_some_and(|v| v.status == "closed") {
            ("Disconnected", t.danger)
        } else if view.is_some_and(|v| v.status == "invalid") {
            ("Invalid code", t.danger)
        } else if let Some(diagnostic) = self.active_diagnostic() {
            match diagnostic_tone(&diagnostic.code) {
                Tone::Warning => ("Audio warning", t.gold),
                _ => ("Error", t.danger),
            }
        } else if view.is_some_and(|v| v.saving) || self.close.saving() {
            ("Saving", t.gold)
        } else if self.document.pending.is_some() && self.document.playlist.bounce.is_some() {
            ("Bouncing track", t.gold)
        } else if self.document.pending.is_some()
            || view.is_some_and(|v| v.saving || v.status != "ready")
        {
            ("Syncing", t.gold)
        } else if self.code.dirty {
            ("Editing", t.gold)
        } else if view.is_some() && !self.document_ready() {
            ("Updating audio", t.gold)
        } else if view.is_some_and(|v| v.modified) {
            ("Modified", t.gold)
        } else if view.is_some() {
            ("Saved", t.accent)
        } else {
            ("Preview", t.muted)
        }
    }

    pub(crate) fn engine_alert(&self) -> bool {
        self.playback.faults > 0 || self.playback.xruns > 0
    }

    pub(crate) fn footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let (label, color) = self.document_state();
        div()
            .h(px(crate::ui::tokens::size::STATUS_BAR))
            .flex_shrink_0()
            .px_3()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .bg(rgb(t.bg))
            .text_size(px(font::CAPTION))
            .child(
                div()
                    .id("document-status")
                    .h(px(crate::ui::tokens::size::COMPACT))
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(px(radius::MD))
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(t.button)))
                    .when(self.status_details, |d| d.bg(rgb(t.button)))
                    .child(div().size(px(7.)).rounded_full().bg(rgb(color)))
                    .child(div().text_color(rgb(t.muted)).child(label))
                    .when_some(self.document.view.as_ref(), |d, view| {
                        let archive = view.archive_path.is_some();
                        d.child(div().w(px(1.)).h(px(11.)).bg(rgb(t.border_strong)))
                            .child(div().text_color(rgb(t.muted)).child(if archive {
                                ".oxi"
                            } else {
                                "TypeScript"
                            }))
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.status_details = !this.status_details;
                        cx.notify();
                    })),
            )
            .when_some(self.document.saved_copy.clone(), |d, path| {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                d.child(
                    t.ghost("reveal-archive-copy", format!("Copy saved · {name} ↗"))
                        .h(px(20.))
                        .max_w(px(310.))
                        .truncate()
                        .text_color(rgb(t.accent))
                        .text_size(px(font::CAPTION))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.reveal_path(&path);
                            this.document.saved_copy = None;
                            cx.notify();
                        })),
                )
            })
            .child(div().flex_1())
            .child(
                t.icon_tool(
                    "scopes",
                    crate::ui::icons::Icon::Wave,
                    "Show / hide analysis",
                    self.show_scopes,
                )
                .size(px(24.))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.show_scopes = !this.show_scopes;
                    cx.notify();
                })),
            )
            .child(
                div()
                    .id("engine-status")
                    .h(px(crate::ui::tokens::size::COMPACT))
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(px(radius::MD))
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(t.button)))
                    .when(self.status_details, |d| d.bg(rgb(t.button)))
                    .text_color(rgb(t.muted))
                    .when(self.engine_alert(), |d| {
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .text_color(rgb(t.danger))
                                .child(crate::ui::icons::icon(
                                    crate::ui::icons::Icon::Alert,
                                    t.danger,
                                ))
                                .child("Audio alerts"),
                        )
                    })
                    .child(
                        div()
                            .font(crate::ui::theme::numeric_font(FontWeight::MEDIUM))
                            .child(format!("CPU {:>4.1}%", self.playback.load * 100.)),
                    )
                    .child(crate::ui::icons::icon(
                        if self.status_details {
                            crate::ui::icons::Icon::ChevronDown
                        } else {
                            crate::ui::icons::Icon::ChevronUp
                        },
                        t.muted,
                    ))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.status_details = !this.status_details;
                        cx.notify();
                    })),
            )
    }
}
