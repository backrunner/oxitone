use crate::{
    app::preview::Preview,
    mixer::model,
    mixer::routing::routes::{Route, RouteKind},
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
    let theme = this.theme;
    let (id, name, glyph) = match direction {
        Direction::Incoming => (&route.source, &route.source_name, Icon::Input),
        Direction::Outgoing => (&route.destination, &route.destination_name, Icon::Output),
    };
    let target = id.clone();
    let help = format!("Show {name}");
    let tint = if route.kind == RouteKind::Sidechain {
        theme.gold
    } else {
        theme.accent
    };
    let direct = route.is_output();
    let is_send = matches!(route.kind, RouteKind::Send | RouteKind::Sidechain);
    let is_master = route.kind == RouteKind::Master;
    let mut el = div()
        .id(SharedString::from(format!(
            "route-{}-{}-{:?}-{id}",
            route.source, route.destination, route.kind
        )))
        .p_2()
        .bg(rgb(theme.panel))
        .tooltip(move |_, cx| crate::ui::controls::tip(theme, help.clone(), cx))
        .cursor_pointer()
        .hover(move |s| s.bg(rgb(theme.button)))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.select_mixer(&target);
            cx.notify();
        }))
        .child(
            div()
                .flex()
                .gap_2()
                .items_center()
                .child(icon(
                    if route.kind == RouteKind::Sidechain {
                        Icon::Route
                    } else {
                        glyph
                    },
                    tint,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(11.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(name.clone()),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(10.))
                        .font(crate::ui::theme::numeric_font(FontWeight::MEDIUM))
                        .text_color(rgb(tint))
                        .child(if direct {
                            "→".into()
                        } else {
                            format!("{:.0}%", route.ratio * 100.)
                        }),
                ),
        )
        .child(
            div()
                .mt_1()
                .flex()
                .justify_between()
                .gap_2()
                .text_size(px(10.))
                .text_color(rgb(theme.muted))
                .child(format!(
                    "{}{}",
                    route.label(),
                    if route.automated { " · Auto" } else { "" }
                ))
                .when(!direct, |d| {
                    d.child(format!("{} dB", model::db(route.ratio as f32)))
                }),
        );
    if !direct {
        el = el.child(
            div()
                .mt_2()
                .h(px(3.))
                .rounded_full()
                .bg(rgb(theme.border))
                .child(
                    div()
                        .h_full()
                        .w(relative((route.ratio as f32).clamp(0., 1.)))
                        .rounded_full()
                        .bg(rgb(tint)),
                ),
        );
    }
    if editable && (is_send || is_master) {
        let src = route.source.clone();
        let dst = route.destination.clone();
        let ratio = route.ratio;
        let pre = route.pre_fader;
        let sc = route.kind == RouteKind::Sidechain;
        let mut bar = div().mt_2().flex().flex_wrap().items_center().gap_1();
        for (label, next_ratio) in [
            ("-10%", (ratio - 0.1).max(0.0)),
            ("+10%", (ratio + 0.1).min(2.0)),
        ] {
            let s = src.clone();
            let d = dst.clone();
            bar = bar.child(
                theme
                    .ghost(
                        SharedString::from(format!("route-step-{s}-{d}-{label}")),
                        label,
                    )
                    .h(px(18.))
                    .px(px(5.))
                    .text_size(px(8.5))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if is_master {
                            this.set_bus_master_send(&s, next_ratio);
                        } else {
                            this.set_bus_send(&s, &d, next_ratio, Some(pre), Some(sc));
                        }
                        cx.stop_propagation();
                        cx.notify();
                    })),
            );
        }
        if is_send {
            let (s_pre, d_pre) = (src.clone(), dst.clone());
            bar = bar.child(
                theme
                    .toggle_chip(
                        format!("route-pre-{src}-{dst}"),
                        "PRE",
                        pre && !sc,
                        theme.secondary,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_bus_send(&s_pre, &d_pre, ratio, Some(!pre), Some(false));
                        cx.stop_propagation();
                        cx.notify();
                    })),
            );
            let (s_sc, d_sc) = (src.clone(), dst.clone());
            bar = bar.child(
                theme
                    .toggle_chip(format!("route-sc-{src}-{dst}"), "SC", sc, theme.gold)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_bus_send(&s_sc, &d_sc, ratio, Some(true), Some(!sc));
                        cx.stop_propagation();
                        cx.notify();
                    })),
            );
            let (s_rm, d_rm) = (src, dst);
            bar = bar.child(
                theme
                    .ghost(SharedString::from(format!("route-rm-{s_rm}-{d_rm}")), "×")
                    .h(px(18.))
                    .px(px(5.))
                    .text_size(px(9.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.remove_bus_send(&s_rm, &d_rm);
                        cx.stop_propagation();
                        cx.notify();
                    })),
            );
        }
        el = el.child(bar);
    }
    el
}
