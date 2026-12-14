//! Navigation remains visible while devices scroll underneath.
use super::layout::Layout;
use crate::{
    app::preview::Preview,
    mixer::model::Strip,
    ui::{
        icons::{icon, Icon},
        tokens::{font, size},
    },
};
use gpui::{prelude::*, *};
use gpui_component::{input::Input, Sizable};

pub fn view(
    this: &Preview,
    strip: &Strip,
    width: f32,
    layout: Layout,
    can_expand: bool,
    cx: &Context<Preview>,
) -> Div {
    let t = this.theme;
    let chain = &this.workspace.chain;
    let total = strip.effects.len();
    let off = strip.effects.iter().filter(|e| e.bypass).count();
    let hits = &chain.hits;
    let current = chain
        .current
        .and_then(|i| hits.binary_search(&i).ok())
        .map_or(0, |i| i + 1);
    let narrow = width < 620.;
    let slot = strip.add_slot();
    let mut bar = t
        .panel_bar()
        .px(px(8.))
        .gap(px(4.))
        .when(!narrow, |d| d.child(t.panel_title(Icon::Effect, "Chain")))
        .child(
            t.panel_context(Some(this.strip_tint(strip)), strip.name.clone())
                .flex_1()
                .when(narrow, |d| d.gap(px(3.))),
        )
        .when(width >= 710., |d| {
            d.child(
                div()
                    .text_size(px(font::SMALL))
                    .text_color(rgb(t.muted))
                    .child(format!("{total} FX")),
            )
        })
        .when(width >= 300. || chain.bypassed, |d| {
            d.child(
                t.tool(
                    "chain-bypassed",
                    if narrow {
                        format!("Off {off}")
                    } else {
                        format!("Bypassed {off}")
                    },
                    chain.bypassed,
                )
                .px(px(6.))
                .tooltip(move |_, cx| crate::ui::controls::tip(t, "Find bypassed effects", cx))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.workspace.chain.bypassed = !this.workspace.chain.bypassed;
                    this.navigate_chain(0);
                    cx.notify();
                })),
            )
        });
    if let Some(input) = &chain.input {
        bar = bar.child(
            div()
                .w(px(if width < 440. {
                    78.
                } else if narrow {
                    100.
                } else {
                    158.
                }))
                .min_w(px(72.))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    Input::new(input)
                        .id("chain-search")
                        .small()
                        .aria_label("Find effects by name or slot")
                        .h(px(size::CONTROL))
                        .cleanable(true)
                        .when(!narrow, |d| d.prefix(icon(Icon::Search, t.muted))),
                ),
        );
    }
    bar = bar.when(chain.searching(), |d| {
        d.child(
            div()
                .text_size(px(font::CAPTION))
                .text_color(rgb(if hits.is_empty() { t.danger } else { t.muted }))
                .child(format!("{current}/{}", hits.len())),
        )
    });
    for (id, glyph, label, step) in [
        ("chain-prev", Icon::Left, "Previous device or match", -1),
        ("chain-next", Icon::Right, "Next device or match", 1),
    ] {
        bar = bar.child(
            t.icon_button(id, glyph, label)
                .size(px(size::COMPACT))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.navigate_chain(step);
                    cx.notify();
                })),
        );
    }
    bar.when(width >= 440. && can_expand, |d| {
        d.child(
            t.icon_tool(
                "chain-compact",
                Icon::Fit,
                "Compact devices",
                layout == Layout::Compact,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.workspace.chain.preferred = Some(if layout == Layout::Devices {
                    Layout::Compact
                } else {
                    Layout::Devices
                });
                cx.notify();
            })),
        )
    })
    .when(this.document.view.is_some(), |d| {
        let add = if width < 440. {
            t.icon_button("chain-add", Icon::Plus, "Add FX")
                .size(px(size::COMPACT))
        } else {
            t.button("chain-add", "+ Add FX").px(px(7.))
        };
        d.child(
            add.opacity(if this.document_ready() { 1. } else { 0.45 })
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.choose_plugin(slot.clone(), window, cx);
                    cx.notify();
                })),
        )
    })
    .child(
        t.icon_button("chain-close", Icon::Close, "Close chain")
            .size(px(size::COMPACT))
            .on_click(cx.listener(|this, _, _, cx| {
                this.set_chain_open(false);
                cx.notify();
            })),
    )
}
