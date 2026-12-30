//! Only the route name navigates. The rail edits gain without changing
//! selection. Tap buttons and removal are independent document operations.
use super::{
    gain::{control, slider, Surface},
    routes::{Route, RouteKind},
};
use crate::{
    app::preview::Preview,
    mixer::{model::db, strip::scale},
    ui::icons::{icon, Icon},
};
use gpui::{prelude::*, *};

#[derive(Clone, Copy)]
pub enum Direction {
    Incoming,
    Outgoing,
}

pub fn card(
    this: &Preview,
    route: &Route,
    direction: Direction,
    editable: bool,
    cx: &mut Context<Preview>,
) -> impl IntoElement {
    let t = this.theme;
    let (id, name, glyph) = match direction {
        Direction::Incoming => (&route.source, &route.source_name, Icon::Input),
        Direction::Outgoing => (&route.destination, &route.destination_name, Icon::Output),
    };
    let target = id.clone();
    let hint = format!("Show {name} · {}", route.label());
    let tint = if matches!(route.kind, RouteKind::Sidechain | RouteKind::Master) {
        t.gold
    } else {
        t.accent
    };
    let send = matches!(route.kind, RouteKind::Send | RouteKind::Sidechain);
    let level = send || route.kind == RouteKind::Master;
    let gain = if level {
        this.mix_value(&route.source, control(route), route.ratio)
    } else {
        1.
    };
    let link = t
        .ghost(
            SharedString::from(format!(
                "route-{}-{}-{:?}-{id}",
                route.source, route.destination, route.kind
            )),
            "",
        )
        .h(px(22.))
        .w_full()
        .gap_1()
        .px_0()
        .child(icon(glyph, tint))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(12.))
                .text_color(rgb(t.text))
                .font_weight(FontWeight::SEMIBOLD)
                .child(name.clone()),
        )
        .when(send && matches!(direction, Direction::Outgoing), |d| {
            d.relative().child(crate::mixer::control::measure(
                this,
                format!("follow-send-{}-{}", route.source, route.destination),
            ))
        })
        .when(level && !editable, |d| {
            d.child(
                div()
                    .text_color(rgb(tint))
                    .text_size(px(10.))
                    .child(format!("{} dB", db(gain))),
            )
        })
        .tooltip(move |_, cx| crate::ui::controls::tip(t, hint.clone(), cx))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.select_mixer(&target);
            cx.stop_propagation();
            cx.notify();
        }));
    let overflow = this.workspace.mixer.max_offset();
    let show_receiver = send
        && editable
        && this.selected_scope == route.source
        && (overflow.x > px(0.) || overflow.y > px(0.));
    let mut item = div()
        .p_2()
        .flex()
        .flex_col()
        .gap_1()
        .rounded(px(4.))
        .bg(rgb(t.panel))
        .child(if show_receiver {
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(div().flex_1().min_w_0().child(link))
                .child(reveal(this, route, cx))
                .into_any_element()
        } else {
            link.into_any_element()
        });
    if level && editable {
        item = item.child(slider(this, route, Surface::Inspector, 35., cx));
        if send {
            item = item.child(taps(this, route, cx));
        }
    } else {
        if level {
            item = item.child(
                div().h(px(3.)).bg(rgb(t.border)).child(
                    div()
                        .h_full()
                        .w(relative(scale::send_position(gain) as f32))
                        .bg(rgb(tint)),
                ),
            );
        }
        item = item.child(
            div()
                .text_size(px(10.))
                .text_color(rgb(t.muted))
                .child(format!(
                    "{}{}",
                    route.label(),
                    if route.automated { " · Auto" } else { "" }
                )),
        );
    }
    item
}

fn reveal(this: &Preview, route: &Route, cx: &Context<Preview>) -> Stateful<Div> {
    let t = this.theme;
    let src = route.source.clone();
    let dst = route.destination.clone();
    let key = format!("reveal-send-{src}-{dst}");
    t.icon_button(
        key.clone(),
        Icon::Fit,
        "Show receiving strip without changing the selected bus",
    )
    .relative()
    .size(px(22.))
    .child(crate::mixer::control::measure(this, key))
    .on_click(cx.listener(move |this, _, _, cx| {
        if this.selected_scope == src {
            this.reveal_send(&dst);
            cx.notify();
        }
        cx.stop_propagation();
    }))
}

fn taps(this: &Preview, route: &Route, cx: &Context<Preview>) -> Div {
    let t = this.theme;
    let level = route.ratio;
    let mut row = div().flex().gap(px(2.)).items_center().w_full();
    let sidechain = route.kind == RouteKind::Sidechain;
    for (label, pre, detector, help) in [
        ("Post", false, false, "Send after the fader"),
        ("Pre", true, false, "Send before the fader"),
        (
            "SC",
            true,
            true,
            "Sidechain · Detector only, before the fader",
        ),
    ] {
        let src = route.source.clone();
        let dst = route.destination.clone();
        let active = sidechain == detector && route.pre_fader == pre;
        let tone = if detector { t.gold } else { t.secondary };
        row = row.child(
            t.toggle_chip(format!("route-{label}-{src}-{dst}"), label, active, tone)
                .w(px(if detector { 27. } else { 35. }))
                .h(px(22.))
                .px(px(2.))
                .text_size(px(10.))
                .tooltip(move |_, cx| crate::ui::controls::tip(t, help, cx))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !active && this.document_ready() {
                        this.set_bus_send(&src, &dst, level, Some(pre), Some(detector));
                    }
                    cx.stop_propagation();
                    cx.notify();
                })),
        );
    }
    let src = route.source.clone();
    let dst = route.destination.clone();
    row.child(div().flex_1()).child(
        t.ghost(SharedString::from(format!("route-rm-{src}-{dst}")), "")
            .size(px(22.))
            .px_0()
            .child(icon(Icon::Close, t.muted))
            .tooltip(move |_, cx| crate::ui::controls::tip(t, "Remove send", cx))
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.document_ready() {
                    this.remove_bus_send(&src, &dst);
                }
                cx.stop_propagation();
                cx.notify();
            })),
    )
}
