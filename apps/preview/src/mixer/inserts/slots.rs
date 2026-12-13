//! Rack rows: the instrument source tile and the FX well's insert, add and overflow rows.
//! Commands live in the shared slot menu; rows expose only the frequent direct gestures.
use crate::{
    app::preview::{alpha, Preview},
    mixer::inserts::insert::{Surface, Zone},
    mixer::inserts::rack_plan::{LINE, ROW, TALL},
    mixer::inserts::slot_controls::{drop_marker, power, probe},
    mixer::inspector::InspectorTab,
    mixer::model::{Strip, STRIP_WIDTH},
    plugin::details::DetailTarget,
    ui::icons::{icon, Icon},
    ui::theme::{Theme, UI_FONT},
};
use gpui::{prelude::*, *};

const NAME_SIZE: f32 = 10.;
/// Well border, row padding and power column left of an insert name; the source tile
/// matches it with its border, padding, color chip and gap.
const LEAD: f32 = 1. + 3. + 14. + 2.;
/// Width a slot name may use before it wraps onto a second line.
const NAME_WIDTH: f32 = STRIP_WIDTH - 12. - LEAD - 5.;

/// First/last position in the well, for dividers and rounded ends.
#[derive(Clone, Copy)]
pub struct Edge {
    pub first: bool,
    pub last: bool,
}

pub fn slot_base(id: String) -> Stateful<Div> {
    div()
        .id(SharedString::from(id))
        .h(px(ROW))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(4.))
        .rounded(px(4.))
        .text_size(px(NAME_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
}

impl Preview {
    /// Row height for `name`: `single` when it fits on one line, otherwise two lines.
    pub fn slot_height(&self, name: &str, single: f32, cx: &App) -> f32 {
        let cache = &self.document.mixer.insert.names;
        let cached = cache.borrow().get(name).copied();
        let width = cached.unwrap_or_else(|| {
            let text = cx.text_system();
            let font = text.resolve_font(&Font {
                weight: FontWeight::MEDIUM,
                ..font(UI_FONT)
            });
            let width = name
                .chars()
                .map(|c| {
                    text.advance(font, px(NAME_SIZE), c)
                        .map_or(0., |s| f32::from(s.width))
                })
                .sum();
            cache.borrow_mut().insert(name.to_owned(), width);
            width
        });
        if width <= NAME_WIDTH {
            single
        } else {
            TALL
        }
    }
}

fn name(text: String, tall: bool, color: u32) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .text_color(rgb(color))
        .when(tall, |d| {
            d.whitespace_normal().line_height(px(12.)).line_clamp(2)
        })
        .when(!tall, |d| d.truncate())
        .child(text)
}

/// Well row frame: a divider above every row but the first, rounded outer ends.
fn row(id: String, height: f32, edge: Edge, t: Theme) -> Stateful<Div> {
    slot_base(id)
        .relative()
        .h(px(height + if edge.first { 0. } else { LINE }))
        .rounded(px(0.))
        .when(!edge.first, |d| d.border_t_1().border_color(rgb(t.border)))
        .when(edge.first, |d| d.rounded_t(px(3.)))
        .when(edge.last, |d| d.rounded_b(px(3.)))
}

pub fn source(
    this: &Preview,
    strip: &Strip,
    tint: u32,
    height: f32,
    cx: &Context<Preview>,
) -> Stateful<Div> {
    let t = this.theme;
    let target = DetailTarget::Instrument(strip.id.clone());
    let (owner, menu_owner) = (strip.id.clone(), strip.id.clone());
    let tip: SharedString = format!("Instrument · {}", strip.kind).into();
    slot_base(format!("rack-instrument-{}", strip.id))
        .h(px(height))
        .pl(px(6.))
        .pr(px(4.))
        .gap(px(6.))
        .bg(alpha(tint, if t.dark { 0.2 } else { 0.14 }))
        .border_1()
        .border_color(alpha(tint, 0.55))
        .hover(move |s| s.bg(alpha(tint, 0.3)))
        .child(
            div()
                .size(px(7.))
                .flex_shrink_0()
                .rounded(px(1.5))
                .bg(rgb(tint)),
        )
        .child(name(strip.kind.clone(), height > ROW + 2., t.text))
        .tooltip(move |_, cx| crate::ui::controls::tip(t, tip.clone(), cx))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.select_mixer(&owner);
            this.open_plugin(target.clone(), cx);
            cx.stop_propagation();
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                this.open_insert_menu(&menu_owner, None, event.position);
                cx.stop_propagation();
                cx.notify();
            }),
        )
}

pub fn insert(
    this: &Preview,
    strip: &Strip,
    index: usize,
    (tint, height): (u32, f32),
    edge: Edge,
    cx: &Context<Preview>,
) -> Stateful<Div> {
    let t = this.theme;
    let effect = &strip.effects[index];
    let target = strip.insert_target(index);
    let key = format!("{}-{index}", strip.id);
    let group = SharedString::from(format!("rack-slot-{key}"));
    let editable = this.document.view.is_some();
    let active = !effect.bypass;
    let (drag_owner, menu_owner, button_owner) =
        (strip.id.clone(), strip.id.clone(), strip.id.clone());
    let marker = this.insert_drop_marker(Surface::Rack, &strip.id, index, strip.effects.len());
    let tip: SharedString = if active {
        effect.name.clone().into()
    } else {
        format!("{} · Bypassed", effect.name).into()
    };
    row(format!("rack-insert-{key}"), height, edge, t)
        .group(group.clone())
        .pl(px(3.))
        .pr(px(4.))
        .gap(px(2.))
        .hover(move |s| s.bg(rgb(t.button_hover)))
        .when(this.insert_dragging(Surface::Rack, &strip.id, index), |d| {
            d.opacity(0.45).bg(alpha(t.accent, 0.12))
        })
        .when(
            this.plugin_drop_target(Surface::Rack, &strip.id, Some(index)),
            |d| d.bg(alpha(t.accent, 0.22)),
        )
        .child(probe(
            this.document.mixer.insert.bounds.clone(),
            (Surface::Rack, strip.id.clone(), Zone::Insert(index)),
        ))
        .when_some(marker, |d, above| d.child(drop_marker(t, above)))
        .child(
            power(t, format!("rack-bypass-{key}"), active, tint, 14.).when(editable, |d| {
                d.on_click(cx.listener(move |this, _, _, cx| {
                    this.set_insert_bypass(&target, active);
                    cx.stop_propagation();
                    cx.notify();
                }))
            }),
        )
        .child(name(
            effect.name.clone(),
            height > ROW,
            if active { t.text } else { t.muted },
        ))
        // Overlay so the hidden menu button never takes width from the name.
        .child(
            div()
                .id(SharedString::from(format!("rack-menu-{key}")))
                .absolute()
                .right(px(2.))
                .top(px((height - 16.) / 2.))
                .size(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(3.))
                .bg(rgb(t.raised))
                .opacity(0.)
                .group_hover(group, |s| s.opacity(1.))
                .hover(move |s| s.bg(rgb(t.button)))
                .child(icon(Icon::ChevronDown, t.muted))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                    this.open_insert_menu(&button_owner, Some(index), event.position());
                    cx.stop_propagation();
                    cx.notify();
                })),
        )
        .tooltip(move |_, cx| crate::ui::controls::tip(t, tip.clone(), cx))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                this.select_mixer(&drag_owner);
                this.begin_insert_drag(Surface::Rack, &drag_owner, index, event);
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

pub fn add(this: &Preview, strip: &Strip, edge: Edge, cx: &Context<Preview>) -> Stateful<Div> {
    let t = this.theme;
    let slot = strip.add_slot();
    row(format!("rack-add-{}", strip.id), ROW, edge, t)
        .justify_center()
        .text_color(rgb(t.muted))
        .opacity(if this.document_ready() { 1. } else { 0.45 })
        .hover(move |s| s.bg(rgb(t.button_hover)).text_color(rgb(t.text)))
        .child("+ Add FX")
        .on_click(cx.listener(move |this, _, window, cx| {
            this.choose_plugin(slot.clone(), window, cx);
            cx.stop_propagation();
            cx.notify();
        }))
}

pub fn more(
    t: Theme,
    strip: &Strip,
    hidden: usize,
    edge: Edge,
    cx: &Context<Preview>,
) -> Stateful<Div> {
    let id = strip.id.clone();
    row(format!("rack-more-{}", strip.id), ROW, edge, t)
        .justify_center()
        .text_color(rgb(t.muted))
        .hover(move |s| s.bg(rgb(t.button_hover)).text_color(rgb(t.text)))
        .child(format!("+{hidden} more"))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.select_mixer(&id);
            this.workspace.inspector_open = true;
            this.workspace.inspector_tab = InspectorTab::Chain;
            cx.stop_propagation();
            cx.notify();
        }))
}
