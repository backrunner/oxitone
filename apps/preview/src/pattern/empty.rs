//! Both the rack and the piano can be opened before a Pattern exists.
use crate::{
    app::preview::Preview,
    document::{project_edit::ProjectEdit, wire::DocumentOperation},
    ui::{
        sketch::{draw, Sketch},
        tokens::font,
    },
    workspace::windows::navigation::View,
};
use gpui::{prelude::*, *};

pub(crate) fn view(this: &Preview, no_clip: bool, cx: &Context<Preview>) -> Div {
    let t = this.theme;
    let mut body = div()
        .size_full()
        .px_3()
        .flex()
        .flex_col()
        .justify_center()
        .items_center()
        .gap(px(9.))
        .overflow_hidden()
        .child(draw(t, Sketch::Keys));
    if this.document.view.is_none() {
        return body.child(t.label(if no_clip {
            "Select a pattern clip in the arrangement"
        } else {
            "No patterns in this project"
        }));
    }
    if no_clip {
        return body
            .child(t.label("Select a clip to edit its notes."))
            .child(
                t.button("select-pattern", "Browse patterns")
                    .on_click(cx.listener(|this, _, w, cx| {
                        this.open_view(View::Patterns, w, cx);
                    })),
            );
    }
    let ready = this.document_ready();
    body = body
        .child(
            div()
                .text_size(px(font::TITLE))
                .font_weight(FontWeight::MEDIUM)
                .child("Piano roll"),
        )
        .child(
            div()
                .text_size(px(font::BODY))
                .text_color(rgb(t.muted))
                .text_center()
                .child("Create a pattern now and place it on a track later."),
        );
    body.child(
        t.button("empty-pattern", "+ New pattern")
            .h(px(28.))
            .text_size(px(font::BODY))
            .when(!ready, |b| b.opacity(0.45))
            .when(ready, |b| {
                b.on_click(cx.listener(|this, _, w, cx| {
                    this.workspace_focus.focus(w, cx);
                    this.after_code(
                        DocumentOperation::Project {
                            edit: ProjectEdit::CreatePattern {
                                length_beats: 4.,
                                name: None,
                                place_on_new_track: None,
                            },
                        },
                        cx,
                    );
                }))
            }),
    )
}
