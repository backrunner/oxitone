//! Direct source selection for the next free Wavetable slot. Existing routes
//! retain their authored slot numbers, including gaps and automation bindings.
use super::{input, menu};
use crate::{
    plugin::{
        details::{ParameterDetail, PluginDetails},
        layout::{
            model::{Choice, Control, Group},
            synth::visibility,
        },
        panel::window::PluginWindow,
    },
    ui::{
        theme::numeric_font,
        tokens::{font, radius},
    },
};
use gpui::{prelude::*, *};

const FAMILIES: [(&str, &[usize]); 4] = [
    ("LFOs", &[1, 2, 13, 14]),
    ("Envelopes", &[3, 4, 5]),
    ("Macros", &[9, 10, 11, 12]),
    ("Performance", &[6, 7, 15, 16, 17, 8]),
];

fn binding<'a>(details: &'a PluginDetails, control: &Control) -> &'a ParameterDetail {
    let id = control.parameter().expect("scalar routing control");
    details
        .parameters
        .iter()
        .find(|p| !p.host && p.spec.id == id)
        .expect("bundled modulation control")
}

pub(crate) fn view(
    this: &PluginWindow,
    groups: &[Group],
    width: f32,
    cx: &mut Context<PluginWindow>,
) -> Div {
    let details = this.details.as_ref().unwrap();
    let t = this.panel_theme();
    let mut routes = div().w_full().flex().flex_col();
    let mut next = None;
    let mut used = 0;
    for (i, group) in groups.iter().enumerate() {
        let source = binding(details, &group.controls[0]);
        if source.value == 0. {
            next.get_or_insert((i, source, &group.controls[0]));
        } else {
            used += 1;
            routes = routes.child(route(this, i, group, width, cx));
        }
    }
    let heading = div()
        .h(px(42.))
        .px_3()
        .flex()
        .items_center()
        .justify_between()
        .border_b_1()
        .border_color(rgb(t.border))
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(font::BODY))
        .child("Modulation routing")
        .child(
            div()
                .font(numeric_font(FontWeight::MEDIUM))
                .text_size(px(font::SMALL))
                .text_color(rgb(t.muted))
                .child(format!("{used} / {} routes", groups.len())),
        );
    let mut root = div().w_full().child(heading).child(routes);
    if let Some((i, source, Control::Choice { options, .. })) = next {
        let intro = format!("Choose a source for route {:02}", i + 1);
        root = root.child(
            div()
                .w_full()
                .p_3()
                .child(
                    div()
                        .mb_2()
                        .text_size(px(font::BODY))
                        .when(!source.automation.is_empty(), |d| d.text_color(rgb(t.gold)))
                        .child(intro),
                )
                .child(picker(this, options, source, width, cx)),
        );
    }
    root
}

fn route(
    this: &PluginWindow,
    i: usize,
    group: &Group,
    width: f32,
    cx: &mut Context<PluginWindow>,
) -> Div {
    let t = this.panel_theme();
    let details = this.details.as_ref().unwrap();
    let mut body = div()
        .flex_1()
        .min_w_0()
        .flex()
        .gap_2()
        .when(width < 800., |d| d.flex_col().gap_0());
    for pair in group.controls.chunks(2) {
        let mut row = div().flex().items_center().gap_2().flex_1().min_w_0();
        for control in pair {
            let cell = input::view(
                &visibility::control(control),
                binding(details, control),
                this,
                cx,
            );
            row = row.child(div().flex_1().min_w_0().child(cell));
        }
        body = body.child(row);
    }
    div()
        .w_full()
        .px_3()
        .py_1()
        .flex()
        .items_center()
        .gap_2()
        .border_b_1()
        .border_color(rgb(t.border))
        .child(
            div()
                .font(numeric_font(FontWeight::SEMIBOLD))
                .text_color(rgb(t.accent))
                .text_size(px(font::SMALL))
                .child(format!("{:02}", i + 1)),
        )
        .child(body)
}

fn picker(
    this: &PluginWindow,
    options: &[Choice],
    source: &ParameterDetail,
    width: f32,
    cx: &mut Context<PluginWindow>,
) -> Div {
    let t = this.panel_theme();
    let mut root = div().w_full().flex().flex_col().gap_2();
    let narrow = width < 720.;
    let per_row = if width < 378. {
        3
    } else if narrow {
        4
    } else {
        6
    };
    for (index, (name, members)) in FAMILIES.iter().enumerate() {
        let color = t.track([2, 0, 3, 1][index]);
        let mut family = div()
            .w_full()
            .flex()
            .gap_2()
            .when(narrow, |d| d.flex_col().gap_1())
            .when(!narrow, |d| d.items_center())
            .child(
                div()
                    .w(px(104.))
                    .border_l_2()
                    .pl_2()
                    .border_color(rgb(color))
                    .text_size(px(font::SMALL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(*name),
            );
        let mut bank = div()
            .flex()
            .flex_col()
            .gap_1()
            .when(!narrow, |d| d.flex_1().min_w_0());
        for chunk in members.chunks(per_row) {
            let mut row = div().w_full().flex().gap_1();
            for &id in chunk {
                let option = &options[id];
                let key = format!("choice:{}:{}", source.spec.id, option.value);
                let button = t
                    .control(key, option.label.clone())
                    .flex_1()
                    .min_w_0()
                    .px_1()
                    .h(px(if narrow { 30. } else { 46. }))
                    .bg(rgb(t.inset))
                    .rounded(px(radius::SM))
                    .border_1()
                    .border_color(rgb(t.border))
                    .hover(move |s| s.border_color(rgb(color)))
                    .active(move |s| s.bg(rgb(t.selected)));
                row = row.child(menu::select(
                    button,
                    option.value,
                    source,
                    this,
                    this.editable,
                    cx,
                ));
            }
            for _ in chunk.len()..per_row {
                row = row.child(div().flex_1().min_w_0().px(px(5.)));
            }
            bank = bank.child(row);
        }
        family = family.child(bank);
        root = root.child(family);
    }
    input::record(menu::automate(root, source, this, cx), source, this)
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/controls/routing.rs"]
mod tests;
