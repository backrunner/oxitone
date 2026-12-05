//! Session popover above the status bar: document revisions and audio engine health.
//! Read-only; it never changes the document or transport.
use crate::ui::tokens::{font, radius};
use crate::{
    app::preview::{alpha, Preview},
    ui::icons::Icon,
    ui::notice::Tone,
    ui::theme::Theme,
};
use gpui::{prelude::*, *};

fn section(t: Theme, title: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .pt(px(10.))
        .border_t_1()
        .border_color(rgb(t.border))
        .child(
            div()
                .text_size(px(font::MICRO))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(t.muted))
                .child(title),
        )
}

fn row(t: Theme, label: &'static str, value: String, alert: bool) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .text_size(px(font::SMALL))
        .child(div().text_color(rgb(t.muted)).child(label))
        .child(
            div()
                .font(crate::ui::theme::numeric_font(FontWeight::MEDIUM))
                .text_color(rgb(if alert { t.danger } else { t.text }))
                .child(value),
        )
}

impl Preview {
    pub(crate) fn status_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let (label, color) = self.document_state();
        let view = self.document.view.as_ref();
        let graph = self.project.as_ref().map_or(0, |p| p.snapshot.revision);
        let rate = self
            .project
            .as_ref()
            .map_or(0., |p| f64::from(p.snapshot.sample_rate));
        let latency = if rate > 0. {
            self.playback.latency as f64 / rate * 1000.
        } else {
            0.
        };
        let load = self.playback.load.clamp(0., 1.) as f32;
        let mut document = section(t, "DOCUMENT");
        if let Some(view) = view {
            document = document
                .child(row(t, "Source revision", view.revision.to_string(), false))
                .child(row(
                    t,
                    "Accepted",
                    view.accepted_revision.to_string(),
                    false,
                ))
                .child(row(t, "Saved", view.saved_revision.to_string(), false));
        }
        document = document.child(row(t, "Audio graph", format!("rev {graph}"), false));
        let engine =
            section(t, "AUDIO ENGINE")
                .child(row(
                    t,
                    "Sample rate",
                    format!("{:.1} kHz", rate / 1000.),
                    false,
                ))
                .child(row(t, "Output latency", format!("{latency:.1} ms"), false))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(row(
                            t,
                            "Engine load",
                            format!("{:.1}%", load * 100.),
                            load > 0.9,
                        ))
                        .child(div().h(px(4.)).rounded_full().bg(rgb(t.border)).child(
                            div().h_full().w(relative(load)).rounded_full().bg(rgb(
                                if load > 0.9 {
                                    t.danger
                                } else if load > 0.7 {
                                    t.gold
                                } else {
                                    t.accent
                                },
                            )),
                        )),
                )
                .child(row(
                    t,
                    "Buffer underruns",
                    self.playback.xruns.to_string(),
                    self.playback.xruns > 0,
                ))
                .child(row(
                    t,
                    "Plugin faults",
                    self.playback.faults.to_string(),
                    self.playback.faults > 0,
                ));
        t.surface()
            .id("status-panel")
            .absolute()
            .right(px(10.))
            .bottom(px(34.))
            .w(px(320.))
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().size(px(8.)).rounded_full().bg(rgb(color)))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(font::TITLE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(label),
                    )
                    .child(
                        t.icon_button("status-panel-close", Icon::Close, "Close")
                            .size(px(24.))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.status_details = false;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .px(px(8.))
                    .py(px(5.))
                    .rounded(px(radius::MD))
                    .bg(alpha(t.text, if t.dark { 0.05 } else { 0.04 }))
                    .text_size(px(font::SMALL))
                    .text_color(rgb(t.muted))
                    .child(self.status.clone()),
            )
            .child(document)
            .child(engine)
            .when(!self.playback.fault_nodes.is_empty(), |d| {
                d.child(t.notice(
                    Tone::Warning,
                    "Plugins reported faults",
                    &self.playback.fault_nodes,
                    4,
                    &[],
                ))
            })
    }
}
