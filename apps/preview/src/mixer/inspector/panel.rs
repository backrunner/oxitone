use crate::{
    app::preview::{alpha, Preview},
    mixer::inserts::insert::{Surface, Zone},
    mixer::model::Strip,
    ui::icons::{icon, Icon},
    workspace::state::Axis,
};
use gpui::{prelude::*, *};
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InspectorTab {
    Chain,
    Routing,
}

pub fn view(
    this: &Preview,
    strip: &Strip,
    width: f32,
    cx: &mut Context<Preview>,
) -> impl IntoElement {
    let theme = this.theme;
    let tint = this.strip_tint(strip);
    let mut tabs = div()
        .flex()
        .px_3()
        .gap_4()
        .h(px(33.))
        .flex_shrink_0()
        .border_b_1()
        .border_color(rgb(theme.border));
    for (tab, label, count) in [
        (InspectorTab::Chain, "Chain", strip.effects.len()),
        (
            InspectorTab::Routing,
            "Routing",
            strip.outputs.len() + strip.inputs.len(),
        ),
    ] {
        tabs = tabs.child(
            theme
                .tab(
                    label,
                    format!("{label}  {count}"),
                    this.workspace.inspector_tab == tab,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.workspace.inspector_tab = tab;
                    this.workspace.inspector.set_offset(point(px(0.), px(0.)));
                    cx.notify();
                })),
        );
    }
    let chain = this.workspace.inspector_tab == InspectorTab::Chain;
    let target = chain && this.plugin_drop_target(Surface::Chain, &strip.id, None);
    let content = match this.workspace.inspector_tab {
        InspectorTab::Routing => crate::mixer::routing::view::view(this, strip, cx),
        InspectorTab::Chain => crate::mixer::chain::panel::view(this, strip, width, cx),
    };
    div()
        .id("mixer-detail-panel")
        .track_focus(&this.inspector_focus)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, window, cx| {
                this.inspector_focus.focus(window, cx);
                cx.stop_propagation();
            }),
        )
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
            let m = event.keystroke.modifiers;
            if !m.alt
                && !m.platform
                && !m.control
                && crate::mixer::actions::scroll_details(
                    &this.workspace.inspector,
                    &event.keystroke.key,
                )
            {
                cx.stop_propagation();
                cx.notify();
            }
        }))
        .w(px(width))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .border_l_1()
        .border_color(rgb(theme.border))
        .bg(rgb(theme.bg))
        .child(
            div()
                .px_3()
                .py_3()
                .flex_shrink_0()
                .flex()
                .gap_3()
                .items_center()
                .bg(rgb(theme.panel))
                .child(
                    div()
                        .size(px(32.))
                        .rounded_md()
                        .bg(alpha(tint, 0.12))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(
                            if strip.instrument {
                                Icon::Wave
                            } else {
                                Icon::Route
                            },
                            tint,
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(strip.name.clone()),
                        )
                        .child(
                            div()
                                .mt_1()
                                .text_size(px(9.))
                                .text_color(rgb(theme.muted))
                                .child(if strip.id == "mix_master" {
                                    format!(
                                        "Stereo output · {} dBTP scope",
                                        crate::mixer::model::db(
                                            this.analysis
                                                .get(&strip.id)
                                                .map_or(0., |a| a.true_peak)
                                        )
                                    )
                                } else {
                                    strip.kind.clone()
                                }),
                        ),
                ),
        )
        .child(tabs)
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .child(
                    div()
                        .id("mixer-inspector-scroll")
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .overflow_y_scroll()
                        .track_scroll(&this.workspace.inspector)
                        .child(content)
                        .when(chain, |d| {
                            d.child(crate::mixer::inserts::slot_controls::probe(
                                this.document.mixer.insert.bounds.clone(),
                                (Surface::Chain, strip.id.clone(), Zone::Strip),
                            ))
                        })
                        .when(target, |d| {
                            d.child(crate::mixer::plugin_drop::highlight(theme))
                        }),
                )
                .child(crate::ui::scrollbar::view(
                    "inspector-scrollbar",
                    Axis::Vertical,
                    &this.workspace.inspector,
                    this,
                    cx,
                )),
        )
}
