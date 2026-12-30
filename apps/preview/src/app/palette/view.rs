//! The floating palette: a query line over a list with one highlighted entry.
use super::catalog::{entries, Entry, Mark};
use crate::{
    app::preview::{alpha, Preview},
    ui::{
        icons::{icon, Icon},
        theme::Theme,
        tokens::{font, radius},
    },
};
use gpui::{prelude::*, *};

const ROW: f32 = 38.;

pub(crate) fn view(this: &Preview, cx: &mut Context<Preview>) -> impl IntoElement {
    let t = this.theme;
    let state = &this.palette;
    let found = entries(this);
    let mut list = div()
        .id("palette-list")
        .max_h(px(ROW * 9.5))
        .overflow_y_scroll()
        .track_scroll(&state.scroll)
        .p(px(6.));
    for (index, entry) in found.iter().enumerate() {
        list = list.child(row(entry, index, index == state.selected, t, cx));
    }
    if found.is_empty() {
        list = list.child(
            div()
                .py_5()
                .text_center()
                .text_size(px(font::BODY))
                .text_color(rgb(t.muted))
                .child("No matching command, track or plugin"),
        );
    }
    let empty = state.query.is_empty();
    let query = div()
        .h(px(50.))
        .px_4()
        .flex()
        .items_center()
        .gap_3()
        .border_b_1()
        .border_color(rgb(t.border))
        .child(icon(Icon::Search, t.accent))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .text_size(px(font::DISPLAY))
                .when(!empty, |d| {
                    d.child(div().truncate().child(state.query.clone()))
                })
                .child(div().w(px(1.5)).h(px(18.)).ml(px(1.)).bg(rgb(t.accent)))
                .when(empty, |d| {
                    d.child(
                        div()
                            .pl(px(2.))
                            .text_color(rgb(t.muted))
                            .child("Search commands, tracks and plugins"),
                    )
                }),
        )
        .child(keycap("esc", t));
    let panel = t
        .dialog()
        .id("command-palette")
        .w(px(580.))
        .max_w(relative(0.9))
        .overflow_hidden()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(query)
        .child(list);
    deferred(
        div()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .flex_col()
            .items_center()
            .pt(relative(0.12))
            .bg(alpha(0x000000, if t.dark { 0.45 } else { 0.18 }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.close_palette(window, cx);
                    cx.stop_propagation();
                }),
            )
            .child(panel),
    )
    .with_priority(2)
}

fn keycap(keys: &'static str, t: Theme) -> Div {
    div()
        .flex_shrink_0()
        .px(px(6.))
        .py(px(2.))
        .rounded(px(radius::SM))
        .bg(rgb(t.button))
        .text_size(px(font::CAPTION))
        .text_color(rgb(t.muted))
        .child(keys)
}

fn row(
    entry: &Entry,
    index: usize,
    selected: bool,
    t: Theme,
    cx: &mut Context<Preview>,
) -> Stateful<Div> {
    let mark = match &entry.mark {
        Mark::Device(_, Some(identity)) => crate::plugin::skin::mark::mark(
            identity.mark,
            crate::plugin::skin::palette::legible(identity.accent, t.panel, 3.5),
            24.,
        ),
        other => {
            let tile = div()
                .size(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(radius::MD))
                .bg(rgb(t.button));
            match other {
                Mark::Icon(kind) => tile.child(icon(*kind, t.muted)),
                Mark::Device(device, _) => tile.child(device.glyph(t.muted, 14.)),
            }
        }
    };
    div()
        .id(("palette-entry", index))
        .h(px(ROW))
        .flex_shrink_0()
        .px_2()
        .flex()
        .items_center()
        .gap_3()
        .rounded(px(radius::MD))
        .cursor_pointer()
        .when(selected, |d| d.bg(rgb(t.selected)))
        .hover(move |d| d.bg(rgb(if selected { t.selected } else { t.button })))
        .child(mark)
        .child(
            div()
                .flex_shrink_0()
                .text_size(px(font::BODY))
                .font_weight(FontWeight::MEDIUM)
                .child(entry.label.clone()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(font::SMALL))
                .text_color(rgb(t.muted))
                .child(entry.detail.clone()),
        )
        .when(!entry.keys.is_empty(), |d| d.child(keycap(entry.keys, t)))
        .on_click(cx.listener(move |this, _, window, cx| {
            this.run_palette_at(index, window, cx);
            cx.stop_propagation();
        }))
}
