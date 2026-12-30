//! A first playable track is an explicit document edit. An empty template stays
//! genuinely empty until the author chooses to add something.
use crate::{
    app::preview::Preview,
    document::{project_edit::ProjectEdit, wire::DocumentOperation},
    ui::{
        sketch::{draw, Sketch},
        tokens::font,
    },
    workspace::layout::{DockMode, EditorMode},
};
use gpui::{prelude::*, *};

impl Preview {
    fn start_instrument_track(&mut self, cx: &mut Context<Self>) {
        if !self.document_ready()
            || self
                .project
                .as_ref()
                .is_none_or(|p| !p.snapshot.tracks.is_empty())
        {
            return;
        }
        self.after_code(
            DocumentOperation::Project {
                edit: ProjectEdit::CreatePattern {
                    name: None,
                    length_beats: 4.,
                    place_on_new_track: Some("Keys".into()),
                },
            },
            cx,
        );
        if self.workspace.mode == EditorMode::Split && !self.document.windows.piano_open {
            self.workspace.dock_open = true;
            if self.workspace.dock == DockMode::Mixer {
                self.workspace.dock = DockMode::Split;
            }
        }
        self.workspace.arrangement.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }
}

pub(super) fn view(this: &Preview, width: f32, cx: &Context<Preview>) -> Option<Div> {
    let song = this.project.as_ref()?;
    if !song.snapshot.tracks.is_empty()
        || this
            .document
            .view
            .as_ref()
            .is_some_and(|doc| doc.generator_jobs.iter().any(|job| job.status == "running"))
    {
        return None;
    }
    let t = this.theme;
    let playlist = &this.document.playlist;
    let h = f32::from(playlist.viewport.get().size.height);
    let bounds = playlist.controls.clone();
    let code_bounds = bounds.clone();
    let ready = this.document_ready();
    let mut body = div()
        .absolute()
        .inset_0()
        .left(px(super::arrangement::SIDEBAR))
        .right(px(10.))
        .flex()
        .flex_col()
        .gap(px(9.))
        .items_center()
        .justify_center()
        .overflow_hidden();
    if h > 200. {
        body = body.child(draw(t, Sketch::Timeline));
    }
    if h > 104. || this.document.view.is_none() {
        body = body.child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(font::DISPLAY))
                .child(if this.document.view.is_some() {
                    "Start your arrangement"
                } else {
                    "No tracks in this project"
                }),
        );
    }
    if this.document.view.is_none() {
        return Some(body.child(t.label("Add a track in the project source.")));
    }
    if h > 144. {
        body = body.child(
            div()
                .text_size(px(font::BODY))
                .text_color(rgb(t.muted))
                .child(if width > 400. {
                    "Add a Wavetable channel and a four-beat pattern at bar 1."
                } else {
                    "Wavetable and a four-beat pattern at bar 1."
                }),
        );
    }
    let add = t
        .primary("first-instrument", "+ Instrument track")
        .relative()
        .h(px(30.))
        .text_size(px(font::BODY))
        .child(
            canvas(
                move |area, _, _| {
                    bounds.borrow_mut().insert("first-instrument".into(), area);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0()
            .size_full(),
        )
        .when(ready, |b| {
            b.on_click(cx.listener(|this, _, w, cx| {
                this.workspace_focus.focus(w, cx);
                this.start_instrument_track(cx);
            }))
        })
        .when(!ready, |b| b.opacity(0.45));
    Some(
        // These controls float over the timeline. A press must never move the cue below.
        body.child(
            div()
                .block_mouse_except_scroll()
                .flex()
                .items_center()
                .gap_2()
                .child(add)
                .when(!this.code_open() && width >= 255., |d| {
                    d.child(
                        t.button("empty-code", "Open code")
                            .relative()
                            .child(
                                canvas(
                                    move |area, _, _| {
                                        code_bounds.borrow_mut().insert("empty-code".into(), area);
                                    },
                                    |_, _, _, _| {},
                                )
                                .absolute()
                                .inset_0()
                                .size_full(),
                            )
                            .h(px(30.))
                            .text_size(px(font::BODY))
                            .on_click(cx.listener(|this, _, w, cx| this.toggle_code(w, cx))),
                    )
                }),
        ),
    )
}
