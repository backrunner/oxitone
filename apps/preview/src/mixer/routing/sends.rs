//! Read-only send rows: destination, level bar and tap marker; clicking follows the route.
use crate::{
    app::preview::Preview,
    mixer::model::db,
    mixer::routing::routes::{Route, RouteKind},
};
use gpui::{prelude::*, *};

pub fn view(this: &Preview, route: &Route, cx: &Context<Preview>) -> Stateful<Div> {
    let t = this.theme;
    let color = if route.kind == RouteKind::Sidechain {
        t.gold
    } else {
        t.secondary
    };
    let target = route.destination.clone();
    let value = if matches!(route.kind, RouteKind::Send | RouteKind::Sidechain) {
        this.mix_value(&route.source, super::gain::control(route), route.ratio)
    } else {
        route.ratio
    };
    let level = crate::mixer::strip::scale::send_position(value) as f32;
    crate::mixer::inserts::slots::slot_base(format!(
        "rack-send-{}-{}-{:?}",
        route.source, route.destination, route.kind
    ))
    .px(px(4.))
    .gap(px(3.))
    .hover(move |s| s.bg(rgb(t.button)))
    .child(
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .text_size(px(9.5))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(route.destination_name.clone()),
                    )
                    .when(route.pre_fader || route.kind == RouteKind::Sidechain, |d| {
                        d.child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(7.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(color))
                                .child(if route.kind == RouteKind::Sidechain {
                                    "SC"
                                } else {
                                    "PRE"
                                }),
                        )
                    }),
            )
            .child(
                div().h(px(3.)).rounded_full().bg(rgb(t.border)).child(
                    div()
                        .h_full()
                        .w(relative(level))
                        .rounded_full()
                        .bg(rgb(color)),
                ),
            ),
    )
    .tooltip({
        let text: SharedString = format!(
            "{} → {} · {} dB · {}{}",
            route.source_name,
            route.destination_name,
            db(value),
            route.tap(),
            if route.automated { " · Automated" } else { "" }
        )
        .into();
        move |_, cx| crate::ui::controls::tip(t, text.clone(), cx)
    })
    .on_click(cx.listener(move |this, _, _, cx| {
        this.select_mixer(&target);
        cx.stop_propagation();
        cx.notify();
    }))
}
