//! Fixed-width, direct alternatives for short two- or three-way settings on simple inserts.
use crate::{
    plugin::{details::ParameterDetail, layout::model::Choice, panel::window::PluginWindow},
    ui::tokens::{font, radius},
};
use gpui::{prelude::*, *};

pub(crate) fn view(
    label: &str,
    options: &[Choice],
    parameter: &ParameterDetail,
    this: &PluginWindow,
    cx: &mut Context<PluginWindow>,
) -> Div {
    let t = this.panel_theme();
    let mut group = div()
        .w_full()
        .flex()
        .items_center()
        .h(px(34.))
        .px(px(3.))
        .gap(px(3.))
        .rounded(px(radius::SM))
        .bg(rgb(t.inset))
        .child(
            div()
                .pl(px(6.))
                .w(px(87.))
                .text_size(px(font::SMALL))
                .text_color(rgb(if parameter.automation.is_empty() {
                    t.muted
                } else {
                    t.gold
                }))
                .child(label.to_owned()),
        );
    for option in options {
        let key = format!("choice:{}:{}", parameter.spec.id, option.value);
        let entry = if parameter.value == option.value {
            t.primary(key, option.label.clone())
        } else {
            t.ghost(key, option.label.clone()).text_color(rgb(t.muted))
        }
        .flex_1()
        .min_w_0()
        .h(px(28.))
        .rounded(px(radius::XS))
        .px_1()
        .font_weight(FontWeight::SEMIBOLD);
        group = group.child(super::menu::select(
            entry,
            option.value,
            parameter,
            this,
            this.editable,
            cx,
        ));
    }
    super::input::record(
        super::menu::automate(group, parameter, this, cx),
        parameter,
        this,
    )
}
