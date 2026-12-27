//! One mixer channel strip, top to bottom: identity, insert/send rack, output,
//! pan, fader/meter, level readout and mute/solo.
use crate::mixer::control::{control, toggle};
use crate::{
    app::preview::{alpha, Preview},
    mixer::inserts::insert::{Surface, Zone},
    mixer::model::{db, Strip, STRIP_WIDTH},
    ui::{
        icons::{icon, Icon},
        theme::mix,
    },
};
use gpui::{prelude::*, *};

const HEADER: f32 = 40.;
const OUTPUT: f32 = 26.;
const FIXED: f32 = 3. + HEADER + OUTPUT + 26. + 26. + 26.;
const RACK: f32 = 78.;
pub const MINIMUM: f32 = FIXED + RACK + 80.;

pub fn view(
    this: &Preview,
    strip: &Strip,
    related: Option<&'static str>,
    height: f32,
    source_height: f32,
    cx: &mut Context<Preview>,
) -> impl IntoElement {
    let theme = this.theme;
    let meter_height = (height - FIXED - RACK).clamp(80., 160.);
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
            height - FIXED - meter_height,
            source_height,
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
                    meter_height,
                    level as f32,
                    peak,
                    rms,
                    tint,
                    theme,
                )),
        )
        .child(
            div().h(px(26.)).flex_shrink_0().px_2().py(px(3.)).child(
                div()
                    .h_full()
                    .flex()
                    .justify_center()
                    .items_baseline()
                    .gap(px(3.))
                    .rounded(px(2.))
                    .bg(rgb(theme.inset))
                    .pt(px(2.))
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
                .h(px(26.))
                .flex_shrink_0()
                .px_2()
                .pb(px(4.))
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

/// Selecting the output follows the connection.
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
    // Keep the destination visible and show the full name on hover.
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
        .py(px(3.))
        .child(
            div()
                .id(SharedString::from(format!("strip-output-{}", strip.id)))
                .h_full()
                .px(px(5.))
                .flex()
                .items_center()
                .gap(px(4.))
                .rounded(px(2.))
                .text_size(px(10.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme.muted))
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
