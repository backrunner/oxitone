//! Track controls gate placements, independently of shared Channel routing.
use crate::{
    app::preview::{alpha, Preview},
    document::project_edit::ProjectEdit,
    document::wire::DocumentOperation,
    export::track::{display_name, header_button},
    ui::{theme::mix, tokens::font},
};
use gpui::{prelude::*, *};
use oxitone_core::wire::TrackSpec;

#[derive(Clone, Copy)]
enum Control {
    Enabled,
    Mute,
    Solo,
}

pub fn view(
    track: &TrackSpec,
    index: usize,
    tint: u32,
    this: &Preview,
    cx: &Context<Preview>,
) -> Div {
    let theme = this.theme;
    let enabled = track.enabled != Some(false);
    let focused = this
        .project
        .as_ref()
        .and_then(|p| {
            p.snapshot
                .pattern_clips
                .iter()
                .find(|clip| Some(&clip.id) == this.selected_clip.as_ref())
        })
        .is_some_and(|clip| clip.track_id == track.id);
    let mut controls = div().flex().items_center().gap_1().flex_shrink_0();
    for (control, key, label, active, tip, color) in [
        (
            Control::Mute,
            "mute",
            "M",
            track.mute == Some(true),
            "Mute track",
            theme.mute,
        ),
        (
            Control::Solo,
            "solo",
            "S",
            track.solo == Some(true),
            "Solo track",
            theme.solo,
        ),
    ] {
        let id = track.id.clone();
        let bounds = this.document.playlist.controls.clone();
        let key = format!("track-{key}-{id}");
        let measure = key.clone();
        controls = controls.child(
            theme
                .toggle_chip(key, label, active, color)
                .relative()
                .opacity(if this.document_ready() { 1. } else { 0.45 })
                .child(
                    canvas(
                        move |area, _, _| {
                            bounds.borrow_mut().insert(measure.clone(), area);
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
                .tooltip(move |_, cx| crate::ui::controls::tip(theme, tip, cx))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.workspace_focus.focus(window, cx);
                    toggle(this, &id, control, !active);
                    cx.stop_propagation();
                    cx.notify();
                })),
        );
    }
    let channels: Vec<_> = this
        .project
        .as_ref()
        .map(|p| {
            track
                .channel_ids
                .iter()
                .filter_map(|id| p.snapshot.channels.iter().find(|c| &c.id == id))
                .filter_map(|c| c.name.clone())
                .filter(|name| Some(name) != track.name.as_ref())
                .collect()
        })
        .unwrap_or_default();
    // Activity follows the Track's Channels' existing analysis; no extra telemetry readers.
    let peak = track
        .channel_ids
        .iter()
        .filter_map(|id| this.analysis.get(id))
        .map(|a| a.peak)
        .fold(0_f32, f32::max);
    let activity = ((20. * peak.max(1e-6).log10() + 60.) / 60.).clamp(0., 1.);
    let id = track.id.clone();
    div()
        .group("track-row")
        .items_center()
        .h(px(crate::playlist::lane::ROW))
        .flex_shrink_0()
        .flex()
        .bg(linear_gradient(
            90.,
            linear_color_stop(
                rgb(mix(theme.panel, tint, if focused { 0.26 } else { 0.10 })),
                0.,
            ),
            linear_color_stop(
                rgb(mix(theme.panel, tint, if focused { 0.09 } else { 0. })),
                0.85,
            ),
        ))
        .border_b_1()
        .border_r_1()
        .border_color(rgb(theme.border))
        .child(
            div()
                .id(SharedString::from(format!("track-enable-{id}")))
                .w(px(9.))
                .mr(px(3.))
                .h_full()
                .py(px(5.))
                .pl(px(3.))
                .flex_shrink_0()
                .cursor_pointer()
                .child(
                    div()
                        .w(px(3.))
                        .h_full()
                        .rounded_full()
                        .bg(alpha(tint, if enabled { 1. } else { 0.22 })),
                )
                .tooltip(move |_, cx| crate::ui::controls::tip(theme, "Enable track", cx))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.workspace_focus.focus(window, cx);
                    toggle(this, &id, Control::Enabled, !enabled);
                    cx.stop_propagation();
                    cx.notify();
                })),
        )
        .child(super::channel_tools::instrument(track, tint, this, cx))
        .child(
            div()
                .h_full()
                .flex_1()
                .min_w_0()
                .pl(px(8.))
                .pr(px(4.))
                .py(px(5.))
                .flex()
                .flex_col()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex_shrink_0()
                                .font(crate::ui::theme::numeric_font(FontWeight::SEMIBOLD))
                                .text_size(px(font::CAPTION))
                                .text_color(rgb(theme.muted))
                                .child(format!("{:02}", index + 1)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(font::BODY))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(if enabled { theme.text } else { theme.muted }))
                                .child(display_name(track, index)),
                        )
                        .when(this.document_ready(), |d| {
                            let remove_id = track.id.clone();
                            d.child(
                                theme
                                    .ghost(
                                        SharedString::from(format!("track-remove-{remove_id}")),
                                        "×",
                                    )
                                    .h(px(18.))
                                    .px(px(4.))
                                    .text_size(px(10.))
                                    .opacity(0.)
                                    .group_hover("track-row", |s| s.opacity(1.))
                                    .tooltip(move |_, cx| {
                                        crate::ui::controls::tip(theme, "Remove track", cx)
                                    })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.workspace_focus.focus(window, cx);
                                        remove_track(this, &remove_id);
                                        cx.stop_propagation();
                                        cx.notify();
                                    })),
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(controls)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(font::CAPTION))
                                .text_color(rgb(theme.muted))
                                .child(channels.join(", ")),
                        )
                        .when(enabled && this.document_ready(), |d| {
                            d.child(super::bounce::header_button(this, track, cx))
                        })
                        .when(this.project.is_some(), |d| {
                            d.child(header_button(this, track, index, cx))
                        }),
                ),
        )
        .child(
            div().h_full().py(px(8.)).pr(px(6.)).flex_shrink_0().child(
                div()
                    .w(px(4.))
                    .h_full()
                    .rounded_full()
                    .flex()
                    .flex_col()
                    .justify_end()
                    .overflow_hidden()
                    .bg(rgb(theme.inset))
                    .child(
                        div()
                            .w_full()
                            .rounded_full()
                            .h(relative(activity))
                            .bg(rgb(if peak >= 1. { theme.danger } else { tint })),
                    ),
            ),
        )
}
fn remove_track(this: &mut Preview, id: &str) {
    let Some(index) = this
        .document
        .view
        .as_ref()
        .and_then(|v| v.arrangement_order.as_ref())
        .and_then(|o| o.tracks.iter().position(|t| t == id))
    else {
        return;
    };
    this.document_request(DocumentOperation::Project {
        edit: ProjectEdit::RemoveTrack { index },
    });
}
fn toggle(this: &mut Preview, id: &str, control: Control, value: bool) {
    let Some(index) = this
        .document
        .view
        .as_ref()
        .and_then(|v| v.arrangement_order.as_ref())
        .and_then(|o| o.tracks.iter().position(|t| t == id))
    else {
        return;
    };
    this.document_request(DocumentOperation::Project {
        edit: ProjectEdit::Track {
            index,
            enabled: matches!(control, Control::Enabled).then_some(value),
            mute: matches!(control, Control::Mute).then_some(value),
            solo: matches!(control, Control::Solo).then_some(value),
        },
    });
}
