//! Standalone project launcher. All actions share File menu destinations and trust checks.
use super::{Action, Desktop};
use crate::{
    app::preview::{alpha, Preview},
    ui::{
        icons::{icon, Icon},
        theme::Theme,
        tokens::{font, radius},
    },
};
use gpui::{prelude::*, *};

pub(super) const COMMANDS: [Action; 3] = [Action::New, Action::Folder, Action::Open];

pub fn view(t: Theme, desktop: &Desktop, cx: &mut Context<Preview>) -> Div {
    let brand = div()
        .flex()
        .items_center()
        .gap_4()
        .child(crate::app::about::logo(t))
        .child(
            div()
                .text_size(px(font::BODY))
                .text_color(rgb(t.muted))
                .child(concat!("v", env!("CARGO_PKG_VERSION"))),
        )
        .child(div().flex_1())
        .child(
            t.ghost("welcome-shortcuts", "Keyboard shortcuts")
                .text_size(px(font::BODY))
                .text_color(rgb(t.muted))
                .on_click(cx.listener(|this, _, w, cx| {
                    this.show_shortcuts = true;
                    this.workspace_focus.focus(w, cx);
                    cx.notify();
                })),
        );
    let mut actions = div()
        .w(px(418.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(super::template::view(t, desktop.template, cx));
    for (index, action) in COMMANDS.into_iter().enumerate() {
        actions = actions.child(command(t, action, desktop.selection == Some(index), cx));
    }
    let mut layout = div()
        .w(px(932.))
        .flex()
        .flex_col()
        .gap(px(24.))
        .child(brand);
    if let Some(error) = &desktop.error {
        layout = layout.child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .p_3()
                .bg(alpha(t.danger, 0.10))
                .rounded(px(radius::MD))
                .child(icon(Icon::Alert, t.danger))
                .child(
                    div()
                        .id("home-error")
                        .flex_1()
                        .min_w_0()
                        .max_h(px(48.))
                        .overflow_y_scroll()
                        .text_size(px(font::BODY))
                        .child(error.clone()),
                )
                .child(
                    t.icon_button("dismiss-project-error", Icon::Close, "Dismiss")
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(desktop) = &mut this.desktop {
                                desktop.error = None;
                            }
                            cx.notify();
                        })),
                ),
        );
    }
    layout.child(
        div()
            .flex()
            .justify_between()
            .child(actions.child(super::history::view(t, desktop, cx)))
            .child(demo(
                t,
                desktop.selection == Some(COMMANDS.len() + desktop.recent.len()),
                cx,
            )),
    )
}

fn command(t: Theme, action: Action, selected: bool, cx: &Context<Preview>) -> Stateful<Div> {
    let (id, label, hint, kind, keys) = match action {
        Action::New => (
            "new-oxi",
            "New project…",
            "Save music and code in one .oxi file",
            Icon::Plus,
            "⌘N",
        ),
        Action::Open => (
            "open-project",
            "Open project…",
            "Choose an .oxi file, a folder or a TypeScript entry",
            Icon::Folder,
            "⌘O",
        ),
        Action::Folder => (
            "new-ts",
            "New TypeScript folder…",
            "Start with editable source files for your IDE",
            Icon::Code,
            "⇧⌘N",
        ),
        Action::Demo => unreachable!(),
    };
    let primary = action == Action::New;
    let ink = if primary { t.on_accent } else { t.text };
    let detail = if primary { t.on_accent } else { t.muted };
    div()
        .id(id)
        .w_full()
        .h(px(56.))
        .flex()
        .items_center()
        .gap_3()
        .px_4()
        .rounded(px(radius::LG))
        .cursor_pointer()
        .bg(rgb(if primary { t.accent } else { t.panel }))
        .border_1()
        .border_color(rgb(if selected {
            ink
        } else if primary {
            t.accent
        } else {
            t.border
        }))
        .hover(move |d| {
            if primary {
                d.bg(alpha(t.accent, 0.86))
            } else {
                d.bg(rgb(t.button_hover))
            }
        })
        .active(move |d| d.opacity(0.82))
        .child(icon(kind, if primary { ink } else { t.accent }))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .gap(px(3.))
                .min_w_0()
                .child(
                    div()
                        .text_color(rgb(ink))
                        .text_size(px(font::DISPLAY))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(font::BODY))
                        .text_color(rgb(detail))
                        .child(hint),
                ),
        )
        .child(
            div()
                .text_size(px(font::TITLE))
                .text_color(rgb(detail))
                .font_weight(FontWeight::MEDIUM)
                .child(keys),
        )
        .on_click(cx.listener(move |this, _, _, cx| this.choose_project(action, cx)))
}

fn demo(t: Theme, selected: bool, cx: &Context<Preview>) -> Stateful<Div> {
    let title = div()
        .flex_1()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(px(font::HEADING))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Glass Harbor"),
        )
        .child(
            div()
                .text_color(rgb(t.muted))
                .text_size(px(font::BODY))
                .child("Demo project  ·  8 tracks  ·  108 BPM  ·  D minor"),
        );
    div()
        .id("demo-project")
        .group("demo")
        .w(px(462.))
        .cursor_pointer()
        .on_click(cx.listener(|this, _, _, cx| this.choose_project(Action::Demo, cx)))
        .child(
            div()
                .w_full()
                .h(px(308.))
                .rounded(px(radius::LG))
                .overflow_hidden()
                .bg(rgb(t.panel))
                .child(img("glass-harbor.png").size_full().rounded(px(radius::LG))),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .pt_4()
                .child(title)
                .child(
                    div()
                        .px_3()
                        .h(px(34.))
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded(px(radius::MD))
                        .border_1()
                        .border_color(rgb(if selected { t.accent } else { t.border_strong }))
                        .group_hover("demo", move |s| s.bg(rgb(t.button_hover)))
                        .text_size(px(font::BODY))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(icon(Icon::Copy, t.accent))
                        .child("Open demo copy…"),
                ),
        )
}
