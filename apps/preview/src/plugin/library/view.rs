//! Search, package input and direct type filters.
use crate::{
    app::preview::Preview,
    ui::icons::{icon, Icon},
};
use gpui::{prelude::*, *};

pub fn search(this: &Preview, cx: &mut Context<Preview>) -> impl IntoElement {
    let t = this.theme;
    let state = &this.document.manager;
    div()
        .id("plugin-search")
        .h(px(28.))
        .flex_1()
        .min_w_0()
        .px_2()
        .flex()
        .items_center()
        .gap_2()
        .rounded(px(crate::ui::tokens::radius::MD))
        .bg(rgb(t.inset))
        .border_1()
        .border_color(rgb(if state.searching && !state.adding {
            t.accent
        } else {
            t.border
        }))
        .cursor(CursorStyle::IBeam)
        .child(icon(Icon::Search, t.muted))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(12.))
                .text_color(rgb(if state.query.is_empty() {
                    t.muted
                } else {
                    t.text
                }))
                .child(if state.query.is_empty() {
                    "Search plugins".into()
                } else {
                    state.query.clone()
                }),
        )
        .when(!state.query.is_empty(), |d| {
            d.child(
                t.icon_button("plugin-search-clear", Icon::Close, "Clear search")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.document.manager.query.clear();
                        cx.stop_propagation();
                        cx.notify();
                    })),
            )
        })
        .on_click(cx.listener(|this, _, window, cx| {
            this.document.manager.adding = false;
            this.document.manager.searching = true;
            this.document.manager.select_all = true;
            this.workspace_focus.focus(window, cx);
            cx.notify();
        }))
}

pub fn install(this: &Preview, cx: &mut Context<Preview>) -> Div {
    let t = this.theme;
    let state = &this.document.manager;
    div()
        .px_2()
        .pb_2()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .id("plugin-package-input")
                .flex_1()
                .min_w_0()
                .h(px(28.))
                .px_2()
                .flex()
                .items_center()
                .bg(rgb(t.bg))
                .border_b_1()
                .border_color(rgb(t.accent))
                .text_size(px(12.))
                .cursor(CursorStyle::IBeam)
                .child(div().truncate().child(if state.package_input.is_empty() {
                    "package@version".into()
                } else {
                    state.package_input.clone()
                }))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.document.manager.searching = true;
                    this.workspace_focus.focus(window, cx);
                    cx.notify();
                })),
        )
        .child(
            t.button("plugin-install-submit", "Install")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.submit_plugin_package();
                    cx.notify();
                })),
        )
        .child(
            t.icon_button(
                "plugin-install-cancel",
                Icon::Close,
                "Cancel installation input",
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.document.manager.adding = false;
                this.document.manager.searching = false;
                this.document.manager.input_error = None;
                cx.notify();
            })),
        )
}

pub fn filters(this: &Preview, cx: &mut Context<Preview>) -> Div {
    let t = this.theme;
    let mut row = div()
        .h(px(34.))
        .flex_shrink_0()
        .px_2()
        .flex()
        .items_center()
        .gap_1()
        .border_b_1()
        .border_color(rgb(t.border));
    for (index, label) in [
        (0, "All"),
        (1, "Instruments"),
        (2, "Effects"),
        (3, "Visualizers"),
    ] {
        row = row.child(
            t.tab(
                format!("plugin-type-{index}"),
                label,
                this.document.manager.category == index,
            )
            .relative()
            .child({
                let bounds = this.document.manager.filter_bounds.clone();
                canvas(
                    move |area, _, _| {
                        let mut values = bounds.get();
                        values[index] = area;
                        bounds.set(values);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full()
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                let state = &mut this.document.manager;
                state.category = index;
                state.section = None;
                state.searching = false;
                state.list_scroll.set_offset(point(px(0.), px(0.)));
                this.workspace_focus.focus(window, cx);
                cx.notify();
            })),
        );
    }
    row
}
