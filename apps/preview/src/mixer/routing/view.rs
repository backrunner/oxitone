use crate::{
    app::preview::Preview,
    mixer::model::{self, Strip},
    mixer::routing::{
        card::{card, Direction},
        picker::Kind,
    },
    ui::icons::{icon, Icon},
    ui::theme::Theme,
};
use gpui::{prelude::*, *};

pub fn view(this: &Preview, strip: &Strip, cx: &mut Context<Preview>) -> Div {
    let theme = this.theme;
    let editable = this.document_ready();
    let mut content = div().p_3().flex().flex_col().gap_2();
    let all = model::strips(this.project.as_ref().unwrap());
    let outputs: Vec<_> = strip.outputs.iter().filter(|r| !r.is_send()).collect();
    content = content.child(section(theme, "Outputs", outputs.len().max(1)));
    if !outputs.is_empty() {
        for route in outputs {
            content = content.child(card(this, route, Direction::Outgoing, editable, cx));
        }
    } else {
        content = content.child(
            div()
                .p_3()
                .bg(rgb(theme.panel))
                .flex()
                .items_center()
                .gap_2()
                .child(icon(Icon::Output, theme.gold))
                .child(div().text_xs().child("Stereo device output")),
        );
    }
    if strip.instrument {
        content = content.children(Kind::Output.view(this, strip, all, cx));
    }
    let send_bus = if strip.instrument {
        strip
            .output()
            .and_then(|output| all.iter().find(|b| b.id == output.destination))
    } else {
        Some(strip)
    }
    .filter(|b| b.id != "mix_master");
    // Instrument MIDI and insert outputs stay visible alongside the receiving bus's sends.
    if strip.instrument && send_bus.is_some() {
        let direct: Vec<_> = strip.sends().collect();
        if !direct.is_empty() {
            content = content.child(section(theme, "Instrument routes", direct.len()));
            for route in direct {
                content = content.child(card(this, route, Direction::Outgoing, false, cx));
            }
        }
    }
    let send_owner = send_bus.unwrap_or(strip);
    let sends: Vec<_> = send_owner.sends().collect();
    if send_bus.is_some() || !sends.is_empty() {
        let label = if strip.instrument && send_bus.is_some() {
            format!("Sends via {}", send_owner.name)
        } else {
            "Sends".into()
        };
        content = content.child(section(theme, &label, sends.len()));
        let picker = send_bus.and_then(|b| Kind::Send.view(this, b, all, cx));
        if sends.is_empty() && picker.is_none() {
            content = content.child(empty(
                theme,
                if editable {
                    "Add another bus to create a send."
                } else {
                    "No sends"
                },
            ));
        }
        for route in sends {
            content = content.child(card(this, route, Direction::Outgoing, editable, cx));
        }
        content = content.children(picker);
    }
    if editable && strip.instrument && send_bus.is_none() {
        content = content.child(empty(
            theme,
            if all.iter().any(|b| !b.instrument && b.id != "mix_master") {
                "Choose a bus as the output to use its sends."
            } else {
                "Add a bus and route this channel to it to use sends."
            },
        ));
    }
    if !strip.instrument {
        content = content.child(section(theme, "Inputs", strip.inputs.len()));
        if strip.inputs.is_empty() {
            content = content.child(empty(theme, "No incoming connections"));
        }
        for route in &strip.inputs {
            content = content.child(card(this, route, Direction::Incoming, false, cx));
        }
    }
    content
}

pub fn section(theme: Theme, title: &str, count: usize) -> Div {
    div()
        .mt_2()
        .mb_1()
        .flex()
        .justify_between()
        .items_center()
        .gap_2()
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme.muted))
        .child(div().flex_1().min_w_0().truncate().child(title.to_owned()))
        .child(div().text_size(px(10.)).child(count.to_string()))
}

pub fn empty(theme: Theme, title: &str) -> Div {
    div()
        .py_2()
        .text_size(px(10.))
        .text_color(rgb(theme.muted))
        .child(title.to_owned())
}
