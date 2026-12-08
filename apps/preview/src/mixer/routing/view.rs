use crate::{
    app::preview::Preview,
    mixer::model::{self, Strip},
    mixer::routing::card::{card, Direction},
    ui::icons::{icon, Icon},
    ui::theme::Theme,
};
use gpui::{prelude::*, *};

pub fn view(this: &Preview, strip: &Strip, cx: &mut Context<Preview>) -> Div {
    let theme = this.theme;
    let editable = this.document_ready();
    let mut content = div().p_3().flex().flex_col().gap_2();
    let mut sends: Vec<_> = strip.sends().collect();
    let project = this.project.as_ref().unwrap();
    let all_strips = model::strips(project);
    let bus = strip
        .instrument
        .then(|| strip.output())
        .flatten()
        .and_then(|r| all_strips.iter().find(|s| s.id == r.destination));
    let send_owner = bus
        .filter(|b| b.id != "mix_master")
        .map(|b| b.id.clone())
        .unwrap_or_else(|| strip.id.clone());
    let label = if let Some(bus) = bus.filter(|b| b.id != "mix_master") {
        sends = bus.sends().collect();
        format!("SENDS VIA {}", bus.name)
    } else {
        "SENDS".into()
    };
    if strip.id != "mix_master" {
        content = content.child(section(theme, &label, sends.len()));
        if sends.is_empty() {
            content = content.child(empty(theme, "No auxiliary sends in this route"));
        }
        for route in &sends {
            content = content.child(card(this, route, Direction::Outgoing, editable, cx));
        }
        if editable
            && send_owner != "mix_master"
            && (!strip.instrument || bus.is_some_and(|b| b.id != "mix_master"))
        {
            let candidates: Vec<(String, String)> = project
                .snapshot
                .mixer_channels
                .iter()
                .filter(|b| {
                    b.id != "mix_master"
                        && b.id != send_owner
                        && !sends.iter().any(|s| s.destination == b.id)
                })
                .map(|b| (b.id.clone(), b.name.clone().unwrap_or_else(|| b.id.clone())))
                .collect();
            if !candidates.is_empty() {
                let mut add_row = div().flex().flex_wrap().items_center().gap_1().mt_1();
                for (dest_id, dest_name) in candidates.into_iter().take(6) {
                    let src = send_owner.clone();
                    let dst = dest_id.clone();
                    add_row = add_row.child(
                        theme
                            .ghost(
                                SharedString::from(format!("add-send-{src}-{dst}")),
                                format!("+ {dest_name}"),
                            )
                            .h(px(20.))
                            .px(px(6.))
                            .text_size(px(9.))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.set_bus_send(&src, &dst, 0.5, Some(false), Some(false));
                                cx.stop_propagation();
                                cx.notify();
                            })),
                    );
                }
                content = content.child(add_row);
            }
        }
    }
    let outputs: Vec<_> = strip.outputs.iter().filter(|r| !r.is_send()).collect();
    content = content.child(section(theme, "OUTPUTS", outputs.len().max(1)));
    if strip.instrument && editable {
        let current_bus = strip
            .output()
            .map(|r| r.destination.as_str())
            .unwrap_or("mix_master");
        let mut bus_row = div().flex().flex_wrap().items_center().gap_1();
        let ch_id = strip.id.clone();
        let mut buses: Vec<(String, String)> = vec![("mix_master".into(), "Master".into())];
        for b in project
            .snapshot
            .mixer_channels
            .iter()
            .filter(|b| b.id != "mix_master")
        {
            buses.push((b.id.clone(), b.name.clone().unwrap_or_else(|| b.id.clone())));
        }
        for (bus_id, bus_name) in buses {
            let active = bus_id == current_bus;
            let cid = ch_id.clone();
            let bid = bus_id.clone();
            bus_row = bus_row.child(
                theme
                    .tool(
                        SharedString::from(format!("route-bus-{cid}-{bid}")),
                        bus_name,
                        active,
                    )
                    .h(px(22.))
                    .px(px(6.))
                    .text_size(px(9.5))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !active {
                            this.route_channel_to_bus(&cid, &bid);
                            cx.notify();
                        }
                    })),
            );
        }
        content = content.child(bus_row);
    }
    if !outputs.is_empty() {
        for route in outputs {
            content = content.child(card(this, route, Direction::Outgoing, editable, cx));
        }
    } else {
        content = content.child(
            div()
                .p_3()
                .rounded_md()
                .bg(rgb(theme.panel))
                .flex()
                .items_center()
                .gap_2()
                .child(icon(Icon::Output, theme.gold))
                .child(div().text_xs().child("Stereo device output")),
        );
    }
    if !strip.instrument {
        content = content.child(section(theme, "INPUTS", strip.inputs.len()));
        if strip.inputs.is_empty() {
            content = content.child(empty(theme, "No incoming connections"));
        }
        for route in &strip.inputs {
            content = content.child(card(this, route, Direction::Incoming, false, cx));
        }
    }
    content.child(
        div()
            .mt_2()
            .text_size(px(9.))
            .text_color(rgb(theme.muted))
            .child(if editable {
                "Edits commit to project source · Select a connection to follow it"
            } else {
                "Initial routing from code · Select a connection to follow it"
            }),
    )
}

pub fn section(theme: Theme, title: &str, count: usize) -> Div {
    div()
        .mt_2()
        .mb_1()
        .flex()
        .justify_between()
        .items_center()
        .gap_2()
        .text_size(px(9.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme.muted))
        .child(div().flex_1().min_w_0().child(title.to_owned()))
        .child(div().text_size(px(9.)).child(count.to_string()))
}

pub fn empty(theme: Theme, title: &str) -> Div {
    div()
        .py_2()
        .text_size(px(10.))
        .text_color(rgb(theme.muted))
        .child(title.to_owned())
}
