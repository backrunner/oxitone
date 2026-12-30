//! Make short option sets directly accessible. Longer sets use the shared picker.
use super::{fields, form::marker, wire::GeneratorField};
use crate::{app::preview::Preview, ui::controls::tip};
use gpui::{prelude::*, *};
use serde_json::Value;

fn collapsible(options: &[String]) -> bool {
    options.len() > 5 || options.iter().any(|s| s.chars().count() > 16)
}

pub(super) fn view(
    this: &Preview,
    key: &str,
    field: &GeneratorField,
    active: &str,
    cx: &Context<Preview>,
) -> Div {
    let t = this.theme;
    let id = &field.id;
    let options = field.options.as_deref().unwrap_or_default();
    if collapsible(options) {
        let target = super::picker::Target::Field {
            key: key.to_owned(),
            id: id.clone(),
        };
        return div()
            .flex()
            .min_w_0()
            .child(super::picker::button(this, target, active, cx));
    }
    let mut choices = div()
        .flex()
        .flex_wrap()
        .gap(px(2.))
        .items_center()
        .min_w_0()
        .rounded(px(crate::ui::tokens::radius::MD))
        .bg(rgb(t.bg))
        .p(px(2.));
    for (index, option) in options.iter().enumerate() {
        let id = id.clone();
        let shown = option.clone();
        let key = key.to_owned();
        let v = option.clone();
        choices = choices.child(
            t.tool(format!("gen-sel-{id}-{index}"), "", active == option)
                .relative()
                .max_w_full()
                .px_2()
                .h(px(24.))
                .child(div().min_w_0().truncate().child(option.clone()))
                .tooltip(move |_, cx| tip(t, shown.clone(), cx))
                .children(marker(this, || format!("select:{id}:{v}")))
                .on_click(cx.listener(move |this, _, _, cx| {
                    fields::set(this, &key, &id, Value::String(v.clone()));
                    cx.notify();
                })),
        );
    }
    div().flex().min_w_0().child(choices)
}
