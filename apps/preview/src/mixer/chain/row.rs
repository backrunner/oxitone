//! Chain panel rows on one column grid: number, power, name, wet/dry knob and menu button.
//! The source row reuses the grid so names and controls align across both cards.
use crate::{
    app::preview::{alpha, Preview},
    mixer::inserts::insert::{Surface, Zone},
    mixer::inserts::slot_controls::{drop_marker, power, probe},
    mixer::model::Strip,
    plugin::details::DetailTarget,
    ui::icons::{icon, Icon},
};
use gpui::{prelude::*, *};

pub const HEIGHT: f32 = 38.;
/// Slot number column and power column; the source tile spans both.
const NUMBER: f32 = 18.;
const POWER: f32 = 14.;
const GAP: f32 = 6.;
/// Right-hand control column: knob plus value, or the source's type label.
pub const CONTROL: f32 = 62.;

/// Card row frame: a divider above every row but the first.
pub fn row(id: String, first: bool, t: crate::ui::theme::Theme) -> Stateful<Div> {
    div()
        .id(SharedString::from(id))
        .relative()
        .h(px(HEIGHT + if first { 0. } else { 1. }))
        .flex_shrink_0()
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(GAP))
        .text_size(px(11.5))
        .cursor_pointer()
        .when(!first, |d| d.border_t_1().border_color(rgb(t.border)))
        // Content masks are rectangular; round hover fills to the card's corners.
        .when(first, |d| d.rounded_t(px(5.)))
}

/// Name that wraps onto a second line instead of being cut.
fn name(text: String, color: u32) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .whitespace_normal()
        .line_height(px(14.))
        .line_clamp(2)
        .text_color(rgb(color))
        .child(text)
}

fn menu_button(
    this: &Preview,
    id: String,
    owner: String,
    index: Option<usize>,
    cx: &Context<Preview>,
) -> Stateful<Div> {
    this.theme
        .icon_button(id, Icon::ChevronDown, "Slot options")
        .size(px(22.))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
            this.open_insert_menu(&owner, index, event.position());
            cx.stop_propagation();
            cx.notify();
        }))
}

pub fn source(this: &Preview, strip: &Strip, cx: &Context<Preview>) -> Stateful<Div> {
    let t = this.theme;
    let tint = this.strip_tint(strip);
    let target = DetailTarget::Instrument(strip.id.clone());
    let owner = strip.id.clone();
    row(format!("chain-source-{}", strip.id), true, t)
        .hover(move |s| s.bg(alpha(tint, 0.12)))
        .child(
            div().w(px(NUMBER + GAP + POWER)).flex_shrink_0().child(
                div()
                    .size(px(24.))
                    .rounded(px(5.))
                    .bg(alpha(tint, if t.dark { 0.22 } else { 0.16 }))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(Icon::Wave, tint)),
            ),
        )
        .child(name(strip.kind.clone(), t.text).font_weight(FontWeight::MEDIUM))
        .child(
            div()
                .w(px(CONTROL))
                .flex_shrink_0()
                .flex()
                .justify_end()
                .text_size(px(9.5))
                .text_color(rgb(t.muted))
                .child("Instrument"),
        )
        .child(menu_button(
            this,
            format!("chain-menu-{}", strip.id),
            strip.id.clone(),
            None,
            cx,
        ))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.open_plugin(target.clone(), cx);
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                this.open_insert_menu(&owner, None, event.position);
                cx.stop_propagation();
                cx.notify();
            }),
        )
}

pub fn insert(
    this: &Preview,
    strip: &Strip,
    index: usize,
    wide: bool,
    cx: &Context<Preview>,
) -> Stateful<Div> {
    let t = this.theme;
    let tint = this.strip_tint(strip);
    let effect = &strip.effects[index];
    let active = !effect.bypass;
    let editable = this.document.view.is_some();
    let key = format!("{}-{index}", strip.id);
    let target = strip.insert_target(index);
    let (drag_owner, menu_owner) = (strip.id.clone(), strip.id.clone());
    let marker = this.insert_drop_marker(Surface::Chain, &strip.id, index, strip.effects.len());
    row(format!("chain-insert-{key}"), index == 0, t)
        .hover(move |s| s.bg(rgb(t.button_hover)))
        .when(
            this.insert_dragging(Surface::Chain, &strip.id, index),
            |d| d.opacity(0.45).bg(alpha(t.accent, 0.12)),
        )
        .when(
            this.plugin_drop_target(Surface::Chain, &strip.id, Some(index)),
            |d| d.bg(alpha(t.accent, 0.22)),
        )
        .child(probe(
            this.document.mixer.insert.bounds.clone(),
            (Surface::Chain, strip.id.clone(), Zone::Insert(index)),
        ))
        .when_some(marker, |d, above| d.child(drop_marker(t, above)))
        .child(
            div()
                .w(px(NUMBER))
                .flex_shrink_0()
                .text_size(px(9.5))
                .font(crate::ui::theme::numeric_font(FontWeight::BOLD))
                .text_color(rgb(t.muted))
                .child(format!("{:02}", index + 1)),
        )
        .child(
            power(t, format!("chain-bypass-{key}"), active, tint, POWER).when(editable, |d| {
                d.on_click(cx.listener(move |this, _, _, cx| {
                    this.set_insert_bypass(&target, active);
                    cx.stop_propagation();
                    cx.notify();
                }))
            }),
        )
        .child(name(
            effect.name.clone(),
            if active { t.text } else { t.muted },
        ))
        .child(if effect.visualizer {
            div()
                .w(px(if wide { CONTROL } else { 54. }))
                .flex_shrink_0()
                .flex()
                .justify_end()
                .text_size(px(9.5))
                .text_color(rgb(t.muted))
                .child("Visualizer")
                .into_any_element()
        } else {
            crate::mixer::chain::mix::knob(this, strip, index, wide, cx).into_any_element()
        })
        .child(menu_button(
            this,
            format!("chain-menu-{key}"),
            strip.id.clone(),
            Some(index),
            cx,
        ))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                this.begin_insert_drag(Surface::Chain, &drag_owner, index, event);
                cx.stop_propagation();
                cx.notify();
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                this.open_insert_menu(&menu_owner, Some(index), event.position);
                cx.stop_propagation();
                cx.notify();
            }),
        )
}
