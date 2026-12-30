//! Each strip aligns its rack, pan, fader, M/S buttons and output with the pinned master.
use crate::mixer::control::{control, toggle};
use crate::{
    app::preview::{alpha, Preview},
    mixer::inserts::insert::{Surface, Zone},
    mixer::model::{db, Strip, STRIP_WIDTH},
    ui::theme::mix,
};
use gpui::{prelude::*, *};

use super::geometry::{Geometry, HEADER};

pub(super) fn view(
    this: &Preview,
    strip: &Strip,
    related: Option<&'static str>,
    geometry: Geometry,
    destinations: Option<&crate::mixer::routing::destinations::Destinations<'_>>,
    cx: &mut Context<Preview>,
) -> impl IntoElement {
    let theme = this.theme;
    let tint = this.strip_tint(strip);
    let selected = this.selected_scope == strip.id;
    let id = strip.id.clone();
    let analysis = this.analysis.get(&strip.id);
    let peak = analysis.map_or(0., |a| a.peak);
    let rms = analysis.map_or(0., |a| a.rms);
    let level = this.mix_value(&strip.id, crate::mixer::edit::Control::Level, strip.level);
    let pan = this.mix_value(&strip.id, crate::mixer::edit::Control::Pan, strip.pan);
    let target = this.plugin_drop_target(Surface::Rack, &strip.id, None);
    div()
        .id(SharedString::from(format!("strip-{}", strip.id)))
        .relative()
        .w(px(STRIP_WIDTH))
        .h(px(geometry.height))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .border_r_1()
        .border_color(rgb(theme.border))
        .bg(linear_gradient(
            180.,
            linear_color_stop(
                rgb(mix(theme.panel, tint, if selected { 0.24 } else { 0.10 })),
                0.,
            ),
            linear_color_stop(
                rgb(mix(theme.panel, tint, if selected { 0.08 } else { 0. })),
                0.6,
            ),
        ))
        .cursor_pointer()
        .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
            this.select_mixer(&id);
            if event.click_count() == 2 {
                this.open_plugin(
                    crate::plugin::details::DetailTarget::Instrument(id.clone()),
                    cx,
                );
            }
            cx.notify();
        }))
        .child(crate::mixer::inserts::slot_controls::probe(
            this.document.mixer.insert.bounds.clone(),
            (Surface::Rack, strip.id.clone(), Zone::Strip),
        ))
        .child(
            div()
                .h(px(3.))
                .flex_shrink_0()
                .bg(alpha(tint, if selected { 1. } else { 0.7 })),
        )
        .child(header(
            this,
            strip,
            related.filter(|_| this.selected_scope != "mix_master"),
            tint,
            cx,
        ))
        .child(crate::mixer::inserts::rack::view(
            this,
            strip,
            geometry.rack,
            geometry.source,
            destinations,
            tint,
            cx,
        ))
        .child(
            control(this, strip, crate::mixer::edit::Control::Pan, pan, cx)
                .child(crate::mixer::meter::pan(pan as f32, tint, theme)),
        )
        .child(
            control(this, strip, crate::mixer::edit::Control::Level, level, cx)
                .px(px(5.))
                .flex_shrink_0()
                .child(crate::mixer::meter::meter(
                    geometry.meter,
                    level as f32,
                    peak,
                    rms,
                    tint,
                    theme,
                )),
        )
        .child(
            div()
                .h(px(28.))
                .flex_shrink_0()
                .px(px(5.))
                .flex()
                .gap(px(2.))
                .items_center()
                .child(toggle(this, strip, false, cx))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_center()
                        .font(crate::ui::theme::numeric_font(FontWeight::SEMIBOLD))
                        .text_size(px(11.))
                        .text_color(rgb(if level > 1. { theme.gold } else { theme.text }))
                        .child(db(level as f32)),
                )
                .child(toggle(this, strip, true, cx)),
        )
        .child(super::output::view(this, strip, related, tint, cx))
        .when(target, |d| {
            d.child(crate::mixer::plugin_drop::highlight(theme))
        })
}

fn header(
    this: &Preview,
    strip: &Strip,
    related: Option<&'static str>,
    tint: u32,
    cx: &Context<Preview>,
) -> Div {
    let master = strip.id == "mix_master";
    let owner = strip.id.clone();
    let t = this.theme;
    let active = this.workspace.chain.open && this.selected_scope == owner;
    let count = strip.effects.len();
    let tip: SharedString = format!(
        "{} · {} effects · {} bypassed",
        strip.name,
        count,
        strip.effects.iter().filter(|e| e.bypass).count()
    )
    .into();
    div()
        .h(px(HEADER))
        .flex_shrink_0()
        .px_2()
        .pt(px(2.))
        .flex()
        .flex_col()
        .gap(px(1.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .text_size(px(crate::ui::tokens::font::MICRO))
                .font(crate::ui::theme::numeric_font(FontWeight::SEMIBOLD))
                .text_color(rgb(crate::ui::theme::mix(tint, t.text, 0.32)))
                .child(if master {
                    "MST".into()
                } else {
                    format!("{:02}", this.strip_number(strip))
                })
                .when_some(related, |d, relation| {
                    d.child(div().text_color(rgb(t.muted)).child(relation))
                })
                .child(
                    t.tool(
                        format!("strip-chain-{owner}"),
                        format!("FX {count}"),
                        active,
                    )
                    .h(px(crate::ui::tokens::size::CHIP))
                    .px(px(2.))
                    .text_size(px(crate::ui::tokens::font::MICRO))
                    .text_color(rgb(if active {
                        t.accent
                    } else if count > 0 {
                        t.text
                    } else {
                        t.muted
                    }))
                    .tooltip(move |_, cx| crate::ui::controls::tip(t, tip.clone(), cx))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_chain(&owner, None);
                        cx.stop_propagation();
                        cx.notify();
                    })),
                ),
        )
        .child(
            div()
                .text_size(px(crate::ui::tokens::font::BODY))
                .font_weight(FontWeight::SEMIBOLD)
                .truncate()
                .child(strip.name.clone()),
        )
}
