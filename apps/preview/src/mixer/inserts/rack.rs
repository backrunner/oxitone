//! Strip rack composition: instrument source, the FX well and sends as separate labelled
//! areas, fitted to the strip height. Slot actions reuse Document transactions; sends navigate.
use crate::{
    app::preview::Preview,
    mixer::inserts::rack_plan::{plan, Entry, AREA_GAP, INSET, LABEL, ROW, SEND_GAP, SOURCE},
    mixer::inserts::slot_controls::label,
    mixer::inserts::slots::Edge,
    mixer::model::Strip,
    mixer::routing::routes::Route,
};
use gpui::{prelude::*, *};

pub fn view(this: &Preview, strip: &Strip, height: f32, tint: u32, cx: &Context<Preview>) -> Div {
    let t = this.theme;
    let source = strip
        .instrument
        .then(|| this.slot_height(&strip.kind, SOURCE, cx));
    let inserts: Vec<f32> = strip
        .effects
        .iter()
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
    let mut prior = false;
    if let Some(height) = source {
        rack = rack.child(crate::mixer::inserts::slots::source(
            this, strip, tint, height, cx,
        ));
        prior = true;
    }
    if !plan.well.is_empty() {
        let count = plan.well.len();
        let mut well = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .rounded(px(4.))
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
                Entry::More(hidden) => {
                    crate::mixer::inserts::slots::more(t, strip, hidden, edge, cx)
                }
            });
        }
        rack = rack
            .when(prior, |d| d.child(div().h(px(AREA_GAP)).flex_shrink_0()))
            .child(label(t, "FX", Some(strip.effects.len()), LABEL))
            .child(well);
        prior = true;
    }
    if plan.sends > 0 {
        let mut list = div().flex().flex_col().gap(px(SEND_GAP));
        for route in sends.iter().take(plan.sends) {
            list = list.child(crate::mixer::routing::sends::view(this, route, cx));
        }
        rack = rack
            .when(prior, |d| d.child(div().h(px(AREA_GAP)).flex_shrink_0()))
            .child(label(t, "SENDS", Some(sends.len()), LABEL))
            .child(list);
    }
    rack
}
