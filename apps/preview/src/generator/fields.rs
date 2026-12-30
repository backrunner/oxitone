//! Lay out a schema in the author's order. A required multiline prompt gets
//! the full width. Short neighbouring controls can share a row on desktops.
use super::{
    form::{field, marker},
    state::GeneratorInputTarget,
    values::default_field_value,
    wire::{GeneratorAction, GeneratorField},
};
use crate::{
    app::preview::Preview,
    ui::{
        controls::tip,
        icons::{icon, Icon},
        tokens::font,
    },
};
use gpui::{prelude::*, *};
use serde_json::Value;
use std::collections::BTreeMap;

fn short(f: &GeneratorField, width: f32) -> bool {
    match f.kind.as_str() {
        "textarea" => !f.required.unwrap_or(false),
        "select" => f.options.as_ref().is_some_and(|options| {
            options
                .iter()
                .map(|s| s.chars().count() * 8 + 20)
                .sum::<usize>()
                <= (width as usize - 48) / 2
        }),
        _ => true,
    }
}

fn pair(a: &GeneratorField, b: &GeneratorField, width: f32) -> bool {
    width >= 556.
        && (a.kind == "textarea") == (b.kind == "textarea")
        && short(a, width)
        && short(b, width)
}

pub(super) fn set(this: &mut Preview, key: &str, id: &str, value: Value) {
    if this.commit_generator_field() {
        this.document.generators.picker = None;
        this.document
            .generators
            .field_values
            .entry(key.into())
            .or_default()
            .insert(id.into(), value);
    }
}

fn cell(
    this: &Preview,
    key: &str,
    values: Option<&BTreeMap<String, Value>>,
    f: &GeneratorField,
    cx: &Context<Preview>,
) -> Div {
    let t = this.theme;
    let current = values
        .and_then(|v| v.get(&f.id))
        .cloned()
        .or_else(|| default_field_value(f));
    let label = f.label.clone();
    let mut caption = div().flex().items_center().gap_1().min_w_0().child(
        div()
            .id(SharedString::from(format!("generator-label-{}", f.id)))
            .min_w_0()
            .truncate()
            .text_size(px(font::SMALL))
            .text_color(rgb(t.text))
            .font_weight(FontWeight::MEDIUM)
            .child(label.clone())
            .tooltip(move |_, cx| tip(t, label.clone(), cx)),
    );
    if f.required == Some(true) {
        caption = caption.child(
            div()
                .text_size(px(font::CAPTION))
                .text_color(rgb(t.muted))
                .child("Required"),
        );
    }
    let body = div().flex_1().min_w_0().flex().flex_col().gap_1();
    if f.kind == "toggle" {
        let on = current.as_ref().and_then(Value::as_bool).unwrap_or(false);
        let id = f.id.clone();
        let key = key.to_owned();
        return body.child(caption).child(
            div().flex().child(
                t.tool(format!("gen-f-{id}"), if on { "On" } else { "Off" }, on)
                    .gap_1()
                    .min_w(px(68.))
                    .relative()
                    .when(on, |d| d.child(icon(Icon::Check, t.accent)))
                    .when(!on, |d| d.bg(rgb(t.button)))
                    .children(marker(this, || format!("toggle:{id}")))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        set(this, &key, &id, Value::Bool(!on));
                        cx.notify();
                    })),
            ),
        );
    }
    if f.kind == "select" {
        let active = current.as_ref().and_then(Value::as_str).unwrap_or("");
        return body
            .child(caption)
            .child(super::choices::view(this, key, f, active, cx));
    }
    let text = match current {
        Some(Value::String(s)) => s,
        Some(Value::Number(n)) => n.as_f64().map_or_else(|| n.to_string(), |v| v.to_string()),
        _ => String::new(),
    };
    let target = GeneratorInputTarget::Field(f.id.clone());
    let multi = f.kind == "textarea";
    if multi
        && this
            .document
            .generators
            .active_input
            .as_ref()
            .is_some_and(|e| e.target == target)
    {
        caption = caption.child(div().flex_1()).child(
            div()
                .text_size(px(font::CAPTION))
                .text_color(rgb(t.muted))
                .child("⇧↵ New line"),
        );
    }
    body.child(caption)
        .child(field(this, &f.label, target, text, multi, cx))
}

pub(super) fn view(
    this: &Preview,
    handle: &str,
    action: &GeneratorAction,
    width: f32,
    cx: &Context<Preview>,
) -> Div {
    let key = format!("{handle}/{}", action.id);
    let values = this.document.generators.field_values.get(&key);
    let mut body = div().flex().flex_col().gap_3().flex_shrink_0();
    let mut fields = action.fields.iter().peekable();
    while let Some(f) = fields.next() {
        let mut row = div().flex().gap_3().child(cell(this, &key, values, f, cx));
        if fields.peek().is_some_and(|next| pair(f, next, width)) {
            row = row.child(cell(this, &key, values, fields.next().unwrap(), cx));
        }
        body = body.child(row);
    }
    body
}

#[cfg(test)]
#[path = "../../tests/unit/generator/fields.rs"]
mod tests;
