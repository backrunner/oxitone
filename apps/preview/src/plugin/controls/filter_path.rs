//! When filter two is bypassed, show the three signal paths in the space
//! reserved for its response. Each path is a real routing parameter edit.
use super::menu;
use crate::{
    plugin::{
        layout::model::{Control, Group},
        panel::window::PluginWindow,
    },
    ui::{
        theme::Theme,
        tokens::{font, radius},
    },
};
use gpui::{prelude::*, *};

pub(crate) fn view(this: &PluginWindow, group: &Group, cx: &mut Context<PluginWindow>) -> Div {
    let Control::Choice {
        parameter, options, ..
    } = &group.controls[0]
    else {
        return div();
    };
    let details = this.details.as_ref().unwrap();
    let routing = details
        .parameters
        .iter()
        .find(|p| !p.host && p.spec.id == *parameter)
        .unwrap();
    let t = this.panel_theme();
    let mut bank = div().w_full().flex().flex_col().gap_1();
    for option in options.iter().skip(1) {
        let mode = option.value as usize;
        let entry = t
            .control(format!("filter-path-{mode}"), "")
            .w_full()
            .h(px(66.))
            .px_3()
            .gap_2()
            .bg(rgb(t.inset))
            .rounded(px(radius::SM))
            .border_1()
            .border_color(rgb(t.border))
            .hover(move |s| s.border_color(rgb(t.accent)))
            .active(move |s| s.bg(rgb(t.selected)))
            .child(
                div()
                    .w(px(62.))
                    .text_size(px(font::SMALL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(option.label.clone()),
            )
            .child(schematic(mode, t));
        bank = bank.child(menu::select(
            entry,
            option.value,
            routing,
            this,
            this.editable,
            cx,
        ));
    }
    menu::automate(bank, routing, this, cx)
}

fn schematic(mode: usize, t: Theme) -> Div {
    let serial = mode == 1;
    let split = mode == 3;
    let y1 = if serial { 22. } else { 10. };
    let y2 = if serial { 22. } else { 34. };
    let x1 = if serial { 0.31 } else { 0.5 };
    let x2 = if serial { 0.69 } else { 0.5 };
    let block = |x: f32, y: f32, color: u32, name: &'static str| {
        div()
            .absolute()
            .left(relative(x))
            .top(px(y - 9.))
            .ml(px(-14.))
            .w(px(28.))
            .h(px(18.))
            .rounded(px(radius::XS))
            .bg(rgb(t.raised))
            .border_1()
            .border_color(rgb(color))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(font::CAPTION))
            .text_color(rgb(t.text))
            .child(name)
    };
    div()
        .flex_1()
        .h(px(44.))
        .relative()
        .child(
            canvas(
                |_, _, _| {},
                move |at, _, window, _| {
                    let wire = |p: &[(f32, f32)], window: &mut Window| {
                        crate::plugin::plot::visuals::trace(
                            at,
                            p.iter().map(|(x, y)| (*x, *y / 44.)),
                            rgb(t.muted).into(),
                            1.25,
                            window,
                        );
                    };
                    if serial {
                        wire(&[(0., 22.), (1., 22.)], window);
                    } else {
                        let start = if split { 0. } else { 0.2 };
                        if !split {
                            wire(&[(0., 22.), (start, 22.)], window);
                            wire(&[(start, y1), (start, y2)], window);
                        }
                        for y in [y1, y2] {
                            wire(&[(start, y), (0.8, y), (0.8, 22.)], window);
                        }
                        wire(&[(0.8, 22.), (1., 22.)], window);
                    }
                    wire(&[(0.97, 18.), (1., 22.), (0.97, 26.)], window);
                },
            )
            .size_full(),
        )
        .child(block(x1, y1, t.faint, "F1"))
        .child(block(x2, y2, t.accent, "F2"))
}
