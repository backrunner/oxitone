//! Workspace diagnostic: one row with a plain-language title, message and stable code. Details
//! that do not fit the row open as a card. Both can copy the text and jump to the source line.
use crate::{
    app::preview::{alpha, Preview},
    engine::model::Diagnostic,
    ui::icons::{icon, Icon},
    ui::island::GUTTER,
    ui::notice::{diagnostic_title, diagnostic_tone},
    ui::tokens::{font, radius},
};
use gpui::{prelude::*, *};

/// Row width taken by the title, code, buttons and padding.
const ROW_CHROME: f32 = 480.;

/// Estimate whether the row shows everything. Erring on the small side only adds a "Show all".
fn fits_row(diagnostic: &Diagnostic, width: f32) -> bool {
    let message = diagnostic.message.trim();
    let text: f32 = message
        .chars()
        .map(|c| if c.is_ascii() { 6.5 } else { font::SMALL })
        .sum();
    diagnostic.path.is_none() && !message.contains('\n') && text <= width - ROW_CHROME
}

pub fn view(
    this: &Preview,
    diagnostic: &Diagnostic,
    width: f32,
    cx: &mut Context<Preview>,
) -> impl IntoElement {
    let expandable = !fits_row(diagnostic, width);
    let body = if expandable && this.diagnostic_expanded {
        card(this, diagnostic, cx).into_any_element()
    } else {
        row(this, diagnostic, expandable, cx).into_any_element()
    };
    div()
        .px(px(GUTTER))
        .pb(px(GUTTER))
        .flex_shrink_0()
        .child(body)
}

fn row(
    this: &Preview,
    diagnostic: &Diagnostic,
    expandable: bool,
    cx: &mut Context<Preview>,
) -> impl IntoElement {
    let t = this.theme;
    let tone = diagnostic_tone(&diagnostic.code);
    let color = t.tone(tone);
    let message = diagnostic.message.trim().lines().next().unwrap_or_default();
    div()
        .id("workspace-diagnostic")
        .h(px(32.))
        .pl(px(10.))
        .pr(px(4.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(radius::LG))
        .bg(rgb(t.notice_bg(tone)))
        .border_1()
        .border_color(alpha(color, 0.45))
        .text_color(rgb(t.text))
        .child(icon(Icon::Alert, color))
        .child(
            div()
                .flex_shrink_0()
                .text_size(px(font::BODY))
                .font_weight(FontWeight::SEMIBOLD)
                .child(diagnostic_title(&diagnostic.code)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(font::SMALL))
                .opacity(0.9)
                .child(message.trim_end().to_owned()),
        )
        .child(t.meta_chip(diagnostic.code.clone()).flex_shrink_0())
        .child(actions(this, diagnostic, expandable, cx))
}

fn card(this: &Preview, diagnostic: &Diagnostic, cx: &mut Context<Preview>) -> impl IntoElement {
    let mut meta = vec![diagnostic.code.clone()];
    meta.extend(diagnostic.path.clone());
    this.theme
        .notice(
            diagnostic_tone(&diagnostic.code),
            diagnostic_title(&diagnostic.code),
            &diagnostic.message,
            40,
            &meta,
        )
        .id("workspace-diagnostic")
        .max_h(px(320.))
        .overflow_y_scroll()
        .child(actions(this, diagnostic, true, cx))
}

fn actions(
    this: &Preview,
    diagnostic: &Diagnostic,
    expandable: bool,
    cx: &mut Context<Preview>,
) -> Div {
    let t = this.theme;
    let label = if this.diagnostic_expanded {
        "Show less"
    } else {
        "Show all"
    };
    let path = diagnostic.path.as_ref();
    let copied = format!(
        "{}: {}{}",
        diagnostic.code,
        diagnostic.message,
        path.map_or_else(String::new, |path| format!(" ({path})"))
    );
    div()
        .flex()
        .items_center()
        .gap_1()
        .flex_shrink_0()
        .when(expandable, |d| {
            d.child(
                t.ghost("diagnostic-expand", label)
                    .h(px(24.))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.diagnostic_expanded = !this.diagnostic_expanded;
                        cx.notify();
                    })),
            )
        })
        .when(this.locates_code_error(&diagnostic.message), |d| {
            d.child(
                t.button("code-show-error", "Show error")
                    .h(px(24.))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.show_code_error(window, cx);
                    })),
            )
        })
        .child(
            t.icon_button("diagnostic-copy", Icon::Copy, "Copy diagnostic")
                .size(px(24.))
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                })),
        )
}

#[cfg(test)]
#[path = "../../tests/unit/app/diagnostic_banner.rs"]
mod tests;
