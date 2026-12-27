//! The launch window presents the three project commands, the bundled song and local history.
use super::{project_name, Action, Desktop};
use crate::{
    app::preview::{alpha, Preview},
    ui::{
        icons::{icon, Icon},
        theme::Theme,
        tokens::{elevation, font, radius, Elevation},
    },
};
use gpui::{prelude::*, *};

pub fn view(t: Theme, desktop: &Desktop, cx: &mut Context<Preview>) -> Div {
    let mut body = card(t).child(
        div()
            .flex()
            .justify_between()
            .child(commands(t, cx))
            .child(div().w(px(354.)).child(demo(t, cx))),
    );
    if let Some(error) = &desktop.error {
        body = body.child(
            div()
                .id("home-error")
                .max_h(px(64.))
                .overflow_y_scroll()
                .text_color(rgb(t.danger))
                .text_size(px(font::BODY))
                .child(error.clone()),
        );
    }
    if !desktop.recent.is_empty() {
        body = body.child(history(t, desktop, cx));
    }
    body
}

fn card(t: Theme) -> Div {
    div()
        .w(px(782.))
        .p(px(32.))
        .flex()
        .flex_col()
        .gap_6()
        .rounded(px(18.))
        .bg(alpha(t.panel, 0.88))
        .border_1()
        .border_color(rgb(t.border_strong))
        .shadow(elevation(t, Elevation::Modal))
}

fn commands(t: Theme, cx: &Context<Preview>) -> Div {
    let mut list = div()
        .w(px(282.))
        .flex()
        .flex_col()
        .child(crate::app::about::logo(t))
        .child(div().h(px(24.)));
    for (id, label, kind, keys, action) in [
        (
            "new-oxi",
            "New .oxi project…",
            Icon::Plus,
            "⌘N",
            Action::New,
        ),
        (
            "open-project",
            "Open project…",
            Icon::Folder,
            "⌘O",
            Action::Open,
        ),
        (
            "new-ts",
            "New TypeScript folder…",
            Icon::Code,
            "⇧⌘N",
            Action::Folder,
        ),
    ] {
        list = list.child(
            div()
                .id(id)
                .h(px(44.))
                .rounded(px(radius::LG))
                .flex()
                .items_center()
                .gap_3()
                .px_2()
                .cursor_pointer()
                .hover(move |d| d.bg(rgb(t.button_hover)))
                .on_click(cx.listener(move |this, _, _, cx| this.choose_project(action, cx)))
                .child(
                    div()
                        .size(px(30.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(radius::LG))
                        .bg(alpha(t.accent, 0.14))
                        .child(icon(kind, t.accent)),
                )
                .child(div().flex_1().font_weight(FontWeight::MEDIUM).child(label))
                .child(
                    div()
                        .text_size(px(font::BODY))
                        .text_color(rgb(t.muted))
                        .child(keys),
                ),
        );
    }
    list.child(
        div()
            .pt_3()
            .px_2()
            .text_size(px(font::BODY))
            .text_color(rgb(t.muted))
            .child("Or drop a project here to open it."),
    )
}

fn demo(t: Theme, cx: &Context<Preview>) -> Stateful<Div> {
    div()
        .id("demo-project")
        .cursor_pointer()
        .group("open-demo")
        .on_click(cx.listener(|this, _, _, cx| this.choose_project(Action::Demo, cx)))
        .child(
            div()
                .w_full()
                .h(px(176.))
                .rounded(px(radius::XL))
                .overflow_hidden()
                .child(super::cover::sleeve()),
        )
        .child(
            div()
                .h(px(66.))
                .pt_3()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(font::DISPLAY))
                                .child("Glass Harbor"),
                        )
                        .child(
                            div()
                                .text_color(rgb(t.muted))
                                .text_size(px(font::BODY))
                                .child("8 tracks · 108 BPM · D minor"),
                        ),
                )
                .child(
                    div()
                        .rounded(px(radius::LG))
                        .px_3()
                        .py_2()
                        .bg(rgb(t.accent))
                        .text_color(rgb(t.on_accent))
                        .group_hover("open-demo", move |s| s.bg(alpha(t.accent, 0.85)))
                        .text_size(px(font::BODY))
                        .font_weight(FontWeight::MEDIUM)
                        .child("Open demo copy…"),
                ),
        )
}

fn history(t: Theme, desktop: &Desktop, cx: &Context<Preview>) -> Div {
    let mut list = div()
        .flex()
        .flex_col()
        .border_t_1()
        .border_color(rgb(t.border))
        .child(
            div()
                .py_2()
                .px_2()
                .text_color(rgb(t.muted))
                .text_size(px(font::SMALL))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Recent projects"),
        );
    for (index, path) in desktop.recent.iter().cloned().enumerate() {
        let kind = match path.extension() {
            Some(ext) if ext.eq_ignore_ascii_case("oxi") => Icon::Arrange,
            Some(ext) if ext == "ts" || ext == "mts" => Icon::Code,
            _ => Icon::Folder,
        };
        list = list.child(
            div()
                .id(("recent", index))
                .flex()
                .gap_3()
                .h(px(34.))
                .items_center()
                .rounded(px(radius::SM))
                .px_2()
                .cursor_pointer()
                .hover(move |d| d.bg(rgb(t.button)))
                .child(icon(kind, t.muted))
                .child(div().w(px(258.)).truncate().child(project_name(&path)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(rgb(t.muted))
                        .text_size(px(font::SMALL))
                        .child(
                            path.parent()
                                .unwrap_or(&path)
                                .to_string_lossy()
                                .into_owned(),
                        ),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(d) = &mut this.desktop {
                        d.select(Action::Open, path.clone());
                    }
                    cx.notify();
                })),
        );
    }
    list
}
