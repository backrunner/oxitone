//! One mixer channel strip, top to bottom: identity, insert/send rack, output,
//! pan, fader/meter, level readout and mute/solo.
use crate::mixer::control::{control, toggle};
use crate::{
    app::preview::{alpha, Preview},
    mixer::inserts::insert::{Surface, Zone},
    mixer::model::{db, Strip, STRIP_WIDTH},
    ui::icons::{icon, Icon},
};
use gpui::{prelude::*, *};

const HEADER: f32 = 40.;
const OUTPUT: f32 = 30.;
/// Strip height outside the flexible rack: color bar, header, output, pan,
/// meter, readout and mute/solo rows.
pub const FIXED: f32 = 3. + HEADER + OUTPUT + 31. + 160. + 30. + 30.;

pub fn view(
    this: &Preview,
    strip: &Strip,
    related: Option<&'static str>,
    height: f32,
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
        .h(px(height))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .border_r_1()
        .border_color(rgb(theme.border))
        .bg(rgb(if selected {
            crate::ui::theme::mix(theme.panel, tint, if theme.dark { 0.1 } else { 0.08 })
        } else {
            theme.panel
        }))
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
        .child(header(this, strip, related, tint, cx))
        .child(crate::mixer::inserts::rack::view(
            this,
            strip,
            height - FIXED,
            tint,
            cx,
        ))
        .child(output(this, strip, related, tint, cx))
        .child(
            control(this, strip, crate::mixer::edit::Control::Pan, pan, cx)
                .child(crate::mixer::meter::pan(pan as f32, tint, theme)),
        )
        .child(
            control(this, strip, crate::mixer::edit::Control::Level, level, cx)
                .px_2()
                .child(crate::mixer::meter::meter(
                    level as f32,
                    peak,
                    rms,
                    tint,
                    theme,
                )),
        )
        .child(
            div().h(px(30.)).flex_shrink_0().px_2().py(px(4.)).child(
                div()
                    .h_full()
                    .flex()
                    .justify_center()
                    .items_baseline()
                    .gap(px(3.))
                    .rounded(px(5.))
                    .bg(rgb(theme.inset))
                    .pt(px(3.))
                    .font(crate::ui::theme::numeric_font(FontWeight::SEMIBOLD))
                    .text_size(px(12.))
                    .child(db(level as f32))
                    .child(
                        div()
                            .text_size(px(9.))
                            .text_color(rgb(theme.muted))
                            .child("dB"),
                    ),
            ),
        )
        .child(
            div()
                .h(px(30.))
                .flex_shrink_0()
                .px_2()
                .pb(px(6.))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .child(toggle(this, strip, false, cx))
                .child(toggle(this, strip, true, cx)),
        )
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
                .text_size(px(8.5))
                .font(crate::ui::theme::numeric_font(FontWeight::BOLD))
                .text_color(rgb(tint))
                .child(if master {
                    "MST".into()
                } else {
                    format!("{:02}", this.strip_number(strip))
                })
                .when_some(related, |d, relation| {
                    d.child(
                        div()
                            .px(px(4.))
                            .rounded(px(3.))
                            .bg(alpha(tint, 0.18))
                            .child(relation),
                    )
                })
                .child(
                    t.tool(
                        format!("strip-chain-{owner}"),
                        format!("FX {count}"),
                        active,
                    )
                    .h(px(crate::ui::tokens::size::CHIP))
                    .px(px(4.))
                    .text_size(px(crate::ui::tokens::font::MICRO))
                    .text_color(rgb(if active {
                        t.accent
                    } else if count > 0 {
                        t.text
                    } else {
                        t.muted
                    }))
                    .bg(if active {
                        rgb(t.selected)
                    } else {
                        alpha(t.muted, 0.1)
                    })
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
                .text_size(px(11.5))
                .font_weight(FontWeight::SEMIBOLD)
                .truncate()
                .child(strip.name.clone()),
        )
}

/// Main output as a compact route chip; selecting it follows the connection.
fn output(
    this: &Preview,
    strip: &Strip,
    related: Option<&'static str>,
    tint: u32,
    cx: &Context<Preview>,
) -> impl IntoElement {
    let theme = this.theme;
    let route = strip.output();
    let destination = route.map(|r| r.destination.clone());
    let label = route.map_or_else(|| "Device".into(), |r| r.destination_name.clone());
    // The chip keeps only the destination so it never truncates; details go in the tip.
    let tip: SharedString = if strip.id == "mix_master" {
        format!("Device output · {} inputs", strip.inputs.len()).into()
    } else {
        format!("Output → {label}").into()
    };
    let color = if related.is_some() { tint } else { theme.muted };
    div()
        .h(px(OUTPUT))
        .flex_shrink_0()
        .px(px(6.))
        .py(px(4.))
        .child(
            div()
                .id(SharedString::from(format!("strip-output-{}", strip.id)))
                .h_full()
                .px(px(5.))
                .flex()
                .items_center()
                .gap(px(4.))
                .rounded(px(4.))
                .bg(rgb(theme.button))
                .text_size(px(10.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(if related.is_some() { tint } else { theme.text }))
                .child(icon(Icon::Output, color))
                .child(div().flex_1().min_w_0().truncate().child(label))
                .tooltip(move |_, cx| crate::ui::controls::tip(theme, tip.clone(), cx))
                .when_some(destination, |d, destination| {
                    d.hover(move |s| s.bg(rgb(theme.button_hover)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select_mixer(&destination);
                            cx.stop_propagation();
                            cx.notify();
                        }))
                }),
        )
}
