//! Keep mode and output in place. Only the selected algorithm's tuning
//! parameters are on the panel. Inspect retains every value and its automation.
use super::window::PluginWindow;
use crate::plugin::{
    controls::{input, switches},
    layout::model::{Control, Group},
};
use gpui::{prelude::*, *};

fn tuning(mode: f64) -> &'static [&'static str] {
    match mode.round() as u8 {
        1 => &["sourceHz", "targetHz"],
        2 => &["shiftHz"],
        _ => &["semitones", "cents"],
    }
}

pub(super) fn view(
    this: &PluginWindow,
    group: &Group,
    width: f32,
    cx: &mut Context<PluginWindow>,
) -> Option<Div> {
    let d = this.details.as_ref()?;
    let pair = |id: &str| {
        let spec = d.parameters.iter().find(|p| !p.host && p.spec.id == id)?;
        let control = group.controls.iter().find(|c| c.parameter() == Some(id))?;
        Some((control, spec))
    };
    let (Control::Choice { options, .. }, mode) = pair("mode")? else {
        return None;
    };
    let selector = switches::view("Mode", options, mode, this, cx);
    let wide = width >= super::fit::ROOMY;
    let mut knobs = div().flex().items_center().flex_1();
    for id in tuning(mode.value) {
        let (control, p) = pair(id)?;
        knobs = knobs.child(div().flex_1().child(input::view(control, p, this, cx)));
    }
    let (control, output) = pair("outputDb")?;
    let dials = div()
        .flex()
        .items_center()
        .when(wide, |d| d.flex_1())
        .when(!wide, |d| d.w_full())
        .child(knobs)
        .child(
            div()
                .w(relative(1. / 3.))
                .border_l_1()
                .border_color(rgb(this.panel_theme().border))
                .child(input::view(control, output, this, cx)),
        );
    Some(
        div()
            .w_full()
            .flex()
            .items_center()
            .border_t_1()
            .border_color(rgb(this.panel_theme().border))
            .p_2()
            .gap_2()
            .when(!wide, |d| d.flex_col())
            .child(
                div()
                    .w_full()
                    .max_w(px(320.))
                    .when(wide, |d| d.w(px(304.)))
                    .child(selector),
            )
            .child(dials),
    )
}
