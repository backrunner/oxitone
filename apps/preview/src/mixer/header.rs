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
            if this.document.windows.mixer_open {
                ""
            } else {
                "Mixer"
            },
        )
        .child(theme.panel_context(None, selected.name.clone()).flex_1())
        .child(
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
        .child(
            theme
                .icon_tool(
                    "mixer-inspector",
                    Icon::Route,
                    "Channel details",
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
                        this.toggle_editor(crate::workspace::layout::EditorMode::Mixer, window);
                        cx.notify();
                    })),
            )
        })
}

fn nudge(scroll: &ScrollHandle, amount: f32) {
    scroll.set_offset(point(
        (scroll.offset().x + px(amount)).clamp(-scroll.max_offset().width, px(0.)),
        scroll.offset().y,
    ));
}
