//! Mixer panel toolbar: selection label, bank navigation and panel layout toggles.
use crate::{
    app::preview::Preview,
    mixer::model::{Strip, STRIP_WIDTH},
    ui::icons::Icon,
};
use gpui::{prelude::*, *};

pub fn view(this: &Preview, selected: &Strip, width: f32, cx: &mut Context<Preview>) -> Div {
    let theme = this.theme;
    theme
        .panel_header(
            Icon::Effect,
            if this.document.windows.mixer_open || width < 510. {
                ""
            } else {
                "Mixer"
            },
        )
        .when(width < 510., |d| d.px(px(4.)).gap(px(2.)))
        .child(theme.panel_context(None, selected.name.clone()).flex_1())
        .when(this.document_ready(), |d| {
            let sel_id = selected.id.clone();
            let sel_inst = selected.instrument;
            let removable = sel_inst || sel_id != "mix_master";
            d.child(
                theme
                    .ghost("mixer-add-channel", "+ Ch")
                    .when(width < 510., |d| d.px(px(5.)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.create_channel();
                        cx.notify();
                    })),
            )
            .child(
                theme
                    .ghost("mixer-add-bus", "+ Bus")
                    .when(width < 510., |d| d.px(px(5.)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.create_bus();
                        cx.notify();
                    })),
            )
            .when(removable, |d| {
                d.child(
                    theme
                        .ghost("mixer-remove-strip", "×")
                        .when(width < 510., |d| d.px(px(5.)))
                        .tooltip(move |_, cx| {
                            crate::ui::controls::tip(
                                theme,
                                if sel_inst {
                                    "Remove channel"
                                } else {
                                    "Remove bus"
                                },
                                cx,
                            )
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.remove_mixer_strip(&sel_id, sel_inst);
                            cx.notify();
                        })),
                )
            })
        })
        .child(
            theme
                .tool("mixer-chain", "Chain", this.workspace.chain.open)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_chain_open(!this.workspace.chain.open);
                    cx.notify();
                })),
        )
        .when(width >= 405., |bar| {
            bar.child(
                theme
                    .icon_button("mixer-prev", Icon::Left, "Previous channels")
                    .on_click(cx.listener(|this, _, _, cx| {
                        nudge(&this.workspace.mixer, STRIP_WIDTH * 2.);
                        cx.notify();
                    })),
            )
            .child(
                theme
                    .icon_button("mixer-next", Icon::Right, "Next channels")
                    .on_click(cx.listener(|this, _, _, cx| {
                        nudge(&this.workspace.mixer, -STRIP_WIDTH * 2.);
                        cx.notify();
                    })),
            )
        })
        .child(
            theme
                .icon_tool(
                    "mixer-inspector",
                    Icon::Route,
                    "Routing",
                    this.workspace.inspector_open,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.workspace.inspector_open = !this.workspace.inspector_open;
                    cx.notify();
                })),
        )
        .when(width > 700., |d| {
            d.child(
                theme
                    .tool(
                        "mixer-routing-map",
                        "Routing map",
                        this.workspace.mixer_flow_open,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.workspace.mixer_flow_open = !this.workspace.mixer_flow_open;
                        cx.notify();
                    })),
            )
        })
        .when(!this.document.windows.mixer_open, |d| {
            d.child(
                theme
                    .icon_button("mixer-float", Icon::Restore, "Float / dock mixer")
                    .on_click(cx.listener(|this, _, window, cx| {
                        if this.document.windows.mixer_open {
                            this.dock_editor(
                                crate::workspace::windows::manager::WindowId::Mixer,
                                window,
                                cx,
                            );
                        } else {
                            this.float_editor(crate::workspace::layout::EditorMode::Mixer);
                        }
                        cx.notify();
                    })),
            )
        })
        .when(!this.document.windows.mixer_open, |d| {
            d.child(
                theme
                    .icon_button(
                        "mixer-expand",
                        if this.workspace.mode == crate::workspace::layout::EditorMode::Mixer {
                            Icon::Restore
                        } else {
                            Icon::Maximize
                        },
                        "Maximize / restore · F9",
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.toggle_editor(crate::workspace::layout::EditorMode::Mixer, window, cx);
                        cx.notify();
                    })),
            )
        })
}

fn nudge(scroll: &ScrollHandle, amount: f32) {
    scroll.set_offset(point(
        (scroll.offset().x + px(amount)).clamp(-scroll.max_offset().x, px(0.)),
        scroll.offset().y,
    ));
}
