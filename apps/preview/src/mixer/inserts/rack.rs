//! Strip rack composition: instrument source, the FX well and sends as separate labelled
//! areas, fitted to the strip height. Slot actions reuse Document transactions; sends navigate.
use crate::{
    app::preview::Preview,
    mixer::inserts::rack_plan::{
        measurement_limit, plan, Entry, AREA_GAP, INSET, LABEL, ROW, SEND_GAP,
    },
    mixer::inserts::slot_controls::label,
    mixer::inserts::slots::Edge,
    mixer::model::Strip,
    mixer::routing::routes::Route,
};
use gpui::{prelude::*, *};

pub fn view(
    this: &Preview,
    strip: &Strip,
    height: f32,
    source: f32,
    destinations: Option<&crate::mixer::routing::destinations::Destinations<'_>>,
    tint: u32,
    cx: &Context<Preview>,
) -> Div {
    let t = this.theme;
    let inserts: Vec<f32> = strip
        .effects
        .iter()
        .take(measurement_limit(height))
        .map(|e| this.slot_height(&e.name, ROW, cx))
        .collect();
    let sends: Vec<&Route> = strip.sends().collect();
    let plan = plan(
        source,
        &inserts,
        this.document.view.is_some(),
        sends.len(),
        height,
    );
    let mut rack = div()
        .h(px(height.max(0.)))
        .px(px(6.))
        .pt(px(INSET))
        .flex()
        .flex_col()
        .overflow_hidden();
    rack = rack.child(if strip.instrument {
        super::slots::source(this, strip, tint, source, cx)
    } else {
        destinations
            .and_then(|d| d.receiver(this, strip, source, cx))
            .unwrap_or_else(|| inputs(this, strip, source, cx))
    });
    if !plan.well.is_empty() {
        let count = plan.well.len();
        let mut well = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .rounded(px(2.))
            .border_1()
            .border_color(rgb(t.border))
            .bg(rgb(t.inset));
        for (i, entry) in plan.well.iter().enumerate() {
            let edge = Edge {
                first: i == 0,
                last: i + 1 == count,
            };
            well = well.child(match *entry {
                Entry::Insert(index) => crate::mixer::inserts::slots::insert(
                    this,
                    strip,
                    index,
                    (tint, inserts[index]),
                    edge,
                    cx,
                ),
                Entry::Add => crate::mixer::inserts::slots::add(this, strip, edge, cx),
                Entry::More => crate::mixer::inserts::slots::more(t, strip, i, edge, cx),
            });
        }
        rack = rack
            .child(div().h(px(AREA_GAP)).flex_shrink_0())
            .child(well);
    }
    if plan.sends > 0 {
        let mut list = div().flex().flex_col().gap(px(SEND_GAP));
        for route in sends.iter().take(plan.sends) {
            list = list.child(crate::mixer::routing::sends::view(this, route, cx));
        }
        rack = rack
            .child(div().h(px(AREA_GAP)).flex_shrink_0())
            .child(label(t, "SENDS", Some(sends.len()), LABEL))
            .child(list);
    }
    rack
}

fn inputs(this: &Preview, strip: &Strip, height: f32, cx: &Context<Preview>) -> Stateful<Div> {
    use crate::ui::icons::{icon, Icon};
    let t = this.theme;
    let id = strip.id.clone();
    let count = strip.inputs.len();
    let label = if count == 1 {
        "1 input".into()
    } else {
        format!("{count} inputs")
    };
    super::slots::slot_base(format!("rack-inputs-{id}"))
        .h(px(height))
        .px_1()
        .gap(px(2.))
        .text_color(rgb(t.text))
        .hover(move |s| s.bg(rgb(t.button_hover)))
        .child(icon(Icon::Input, t.muted))
        .child(div().flex_1().min_w_0().truncate().child(label))
        .tooltip(move |_, cx| crate::ui::controls::tip(t, "Show input routing", cx))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.select_mixer(&id);
            this.workspace.inspector_open = true;
            cx.stop_propagation();
            cx.notify();
        }))
}
