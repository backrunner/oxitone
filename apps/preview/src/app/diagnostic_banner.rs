//! Workspace diagnostic: plain-language title, readable message, stable code/path and copy.
use crate::{
    app::preview::Preview,
    engine::model::Diagnostic,
    ui::icons::Icon,
    ui::notice::{diagnostic_title, diagnostic_tone},
};
use gpui::{prelude::*, *};

const COLLAPSED_LINES: usize = 3;

pub fn view(
    this: &Preview,
    diagnostic: &Diagnostic,
    cx: &mut Context<Preview>,
) -> impl IntoElement {
    let t = this.theme;
    let expanded = this.diagnostic_expanded;
    let lines = diagnostic
        .message
        .lines()
        .filter(|l| !l.trim().is_empty())
        .count();
    let mut meta = vec![diagnostic.code.clone()];
    meta.extend(diagnostic.path.clone());
    let copied = format!(
        "{}: {}{}",
        diagnostic.code,
        diagnostic.message,
        diagnostic
            .path
            .as_ref()
            .map_or_else(String::new, |path| format!(" ({path})"))
    );
    div().px(px(10.)).pt(px(8.)).flex_shrink_0().child(
        t.notice(
            diagnostic_tone(&diagnostic.code),
            diagnostic_title(&diagnostic.code),
            &diagnostic.message,
            if expanded { 40 } else { COLLAPSED_LINES },
            &meta,
        )
        .id("workspace-diagnostic")
        .max_h(px(if expanded { 320. } else { 160. }))
        .overflow_y_scroll()
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .flex_shrink_0()
                .when(lines > COLLAPSED_LINES, |d| {
                    d.child(
                        t.ghost(
                            "diagnostic-expand",
                            if expanded { "Show less" } else { "Show all" },
                        )
                        .h(px(24.))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.diagnostic_expanded = !this.diagnostic_expanded;
                            cx.notify();
                        })),
                    )
                })
                .child(
                    t.icon_button("diagnostic-copy", Icon::Copy, "Copy diagnostic")
                        .size(px(24.))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                        })),
                ),
        ),
    )
}
