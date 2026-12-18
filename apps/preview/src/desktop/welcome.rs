//! A window without a project always has a useful starting point.
use super::{project_name, Action, Desktop};
use crate::{
    app::preview::Preview,
    ui::{
        icons::{icon, Icon},
        theme::Theme,
        tokens::{font, radius, size},
    },
};
use gpui::{prelude::*, *};

pub fn view(t: Theme, desktop: &Desktop, cx: &mut Context<Preview>) -> impl IntoElement {
    let title = div()
        .id("welcome-title")
        .h(px(size::TITLEBAR))
        .w_full()
        .window_control_area(WindowControlArea::Drag)
        .on_mouse_down(MouseButton::Left, |event, window, cx| {
            if !window.is_fullscreen() {
                if event.click_count == 2 {
                    window.titlebar_double_click();
                } else {
                    crate::workspace::windows::chrome::start_drag(window, cx);
                }
            }
        });
    let body = if let Some(path) = &desktop.requested {
        trust(t, path, cx).into_any_element()
    } else if let Some(path) = &desktop.loading {
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(icon(Icon::Wave, t.accent))
            .child(format!("Opening {}…", project_name(path)))
            .into_any_element()
    } else {
        super::home::view(t, desktop, cx).into_any_element()
    };
    div()
        .id("desktop-home")
        .when(
            desktop.requested.is_none() && desktop.loading.is_none(),
            |d| {
                d.drag_over::<ExternalPaths>(move |d, _, _, _| d.bg(rgb(t.selected)))
                    .on_drop(cx.listener(|this, files: &ExternalPaths, _, cx| {
                        let Some(desktop) = this.desktop.as_mut() else {
                            return;
                        };
                        if desktop.loading.is_some() || desktop.requested.is_some() {
                            return;
                        }
                        match super::actions::dropped_project(files.paths()) {
                            Ok(path) => desktop.select(Action::Open, path),
                            Err(message) => desktop.error = Some(message.into()),
                        }
                        cx.notify();
                    }))
            },
        )
        .size_full()
        .flex()
        .flex_col()
        .text_size(px(font::TITLE))
        .bg(rgb(t.panel))
        .child(title)
        .child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .pb(px(size::TITLEBAR))
                .child(body),
        )
}

fn trust(t: Theme, path: &std::path::Path, cx: &mut Context<Preview>) -> impl IntoElement {
    let heading = div()
        .flex()
        .items_center()
        .gap_2()
        .child(icon(Icon::Alert, t.gold))
        .child(
            div()
                .text_size(px(font::DISPLAY))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Do you trust this project?"),
        );
    let file = div()
        .id("trust-path")
        .max_h(px(134.))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(project_name(path)),
        )
        .child(
            div()
                .text_color(rgb(t.muted))
                .text_size(px(font::BODY))
                .child(path.to_string_lossy().into_owned()),
        );
    let buttons = div()
        .mt_2()
        .flex()
        .justify_end()
        .gap_2()
        .child(
            t.button("cancel-project", "Cancel")
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(d) = &mut this.desktop {
                        d.requested = None;
                    }
                    cx.notify();
                })),
        )
        .child(
            t.primary("trust-project", "Trust & Open")
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(d) = &mut this.desktop {
                        d.trust();
                    }
                    cx.notify();
                })),
        );
    div().w(px(466.)).flex().flex_col().gap_4().p_6()
        .rounded(px(radius::MD)).bg(rgb(t.raised)).border_1().border_color(rgb(t.border))
        .child(heading)
        .child(file)
        .child("Opening this project runs TypeScript and may load native plugins with your account’s permissions. Only open projects from people you trust.")
        .child(buttons)
}
