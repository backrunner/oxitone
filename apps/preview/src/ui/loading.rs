//! Indeterminate activity follows the UI clock. No audio meter, fake percentage or extra timer.
use super::{theme::Theme, tokens::font};
use crate::app::preview::{alpha, Preview};
use gpui::{prelude::*, *};
use std::{sync::OnceLock, time::Instant};

fn height(index: u8, phase: f32) -> f32 {
    let x = f32::from(index) / 28.;
    let envelope = (x * std::f32::consts::PI).sin();
    let wave = (x * 12. - phase).sin() + 0.47 * (x * 23. + phase * 1.5).cos();
    4. + envelope * (6. + 26. * wave.abs())
}

fn signal(t: Theme, reduced: bool) -> impl IntoElement {
    static START: OnceLock<Instant> = OnceLock::new();
    canvas(
        |_, _, _| {},
        move |area, _, w, _| {
            let phase = if reduced {
                0.
            } else {
                (START.get_or_init(Instant::now).elapsed().as_secs_f64() % 3.) as f32
                    * std::f32::consts::TAU
                    / 3.
            };
            let center = area.center();
            for i in 0..=28 {
                let offset = f32::from(i) - 14.;
                let bar = Bounds::centered_at(
                    center + point(px(offset * 7.), px(0.)),
                    size(px(4.), px(height(i, phase))),
                );
                w.paint_quad(
                    fill(bar, alpha(t.accent, 1. - offset.abs() * 0.043)).corner_radii(px(2.)),
                );
            }
        },
    )
    .w(px(202.))
    .h(px(54.))
    .mb_3()
}

pub(crate) fn view(t: Theme, name: String, status: &'static str, cx: &App) -> Div {
    div()
        .w(px(460.))
        .flex()
        .flex_col()
        .items_center()
        .gap_2()
        .child(signal(t, super::motion::reduced(cx)))
        .child(
            div()
                .max_w_full()
                .truncate()
                .text_size(px(font::HEADING))
                .font_weight(FontWeight::SEMIBOLD)
                .child(name),
        )
        .child(
            div()
                .text_color(rgb(t.muted))
                .text_size(px(font::TITLE))
                .child(status),
        )
}

/// A document can arrive before its first playable snapshot. Never show a spinner for
/// rejected source or a disconnected service, and leave the repair editor accessible.
pub(crate) fn workspace(this: &Preview, cx: &Context<Preview>) -> Div {
    let t = this.theme;
    let body = div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_4();
    let doc = this.document.view.as_ref();
    let failed = doc
        .is_some_and(|v| matches!(v.status.as_str(), "invalid" | "conflict" | "closed"))
        || this.active_diagnostic().is_some();
    if failed {
        let title = match doc.map(|v| v.status.as_str()) {
            Some("closed") => "Project disconnected",
            Some("conflict") => "Resolve the source conflict",
            _ => "Couldn’t build the project",
        };
        return body.child(t.dialog_title(title)).when(
            doc.is_some_and(|v| v.status != "closed"),
            |root| {
                root.child(
                    t.primary("fix-project", "Open source editor")
                        .on_click(cx.listener(|this, _, window, cx| this.toggle_code(window, cx))),
                )
            },
        );
    }
    let name = doc
        .map(|v| crate::desktop::project_name(v.durable_location()))
        .unwrap_or_else(|| "Oxitone".into());
    let status = match doc.map(|v| v.status.as_str()) {
        None => "Waiting for the project…",
        Some("building") => "Building the project…",
        _ => "Preparing the audio engine…",
    };
    body.child(view(t, name, status, cx))
}
