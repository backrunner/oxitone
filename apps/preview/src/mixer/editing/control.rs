//! Interactive wrappers around mixer readouts and measured control bounds.
use crate::{app::preview::Preview, mixer::model::Strip};
use gpui::{prelude::*, *};

pub(crate) fn measure(this: &Preview, key: String) -> impl IntoElement {
    let bounds = this.document.mixer.bounds.clone();
    canvas(
        move |area, _, _| {
            bounds.borrow_mut().insert(key, area);
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
    .size_full()
}

fn badge(label: &'static str, active: bool, color: u32, theme: crate::ui::theme::Theme) -> Div {
    div()
        .w(px(21.))
        .h(px(21.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .text_size(px(10.))
        .font_weight(FontWeight::BOLD)
        .bg(rgb(if active { color } else { theme.button }))
        .text_color(rgb(if active {
            theme.on_color(color)
        } else {
            theme.muted
        }))
        .child(label)
}
pub fn control(
    this: &Preview,
    strip: &Strip,
    kind: crate::mixer::edit::Control,
    value: f64,
    cx: &Context<Preview>,
) -> Stateful<Div> {
    let id = strip.id.clone();
    let instrument = strip.instrument;
    let key = format!(
        "{}-{}",
        id,
        if kind == crate::mixer::edit::Control::Pan {
            "pan"
        } else {
            "level"
        }
    );
    div()
        .id(SharedString::from(format!(
            "mix-control-{}-{}",
            id,
            kind == crate::mixer::edit::Control::Pan
        )))
        .relative()
        .child(measure(this, key))
        .when(this.document_ready(), |div| {
            let pan = kind == crate::mixer::edit::Control::Pan;
            let theme = this.theme;
            div.cursor(if pan {
                CursorStyle::ResizeLeftRight
            } else {
                CursorStyle::ResizeUpDown
            })
            .tooltip(move |_, cx| {
                crate::ui::controls::tip(
                    theme,
                    if pan {
                        if instrument {
                            "Pan · Drag horizontally or vertically · Shift for precision · Double-click to center"
                        } else {
                            "Balance · Drag horizontally or vertically · Shift for precision · Double-click to center"
                        }
                    } else {
                        "Level · Drag vertically · Shift for precision · Double-click for 0 dB"
                    },
                    cx,
                )
            })
        })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event, window, cx| {
                window.focus(&this.workspace_focus, cx);
                this.begin_mix(id.clone(), instrument, kind.clone(), value, event);
                cx.stop_propagation();
                cx.notify();
            }),
        )
        .on_click(|_, _, cx| cx.stop_propagation())
}
pub fn toggle(this: &Preview, strip: &Strip, solo: bool, cx: &Context<Preview>) -> Stateful<Div> {
    let id = strip.id.clone();
    let instrument = strip.instrument;
    let active = if solo { strip.solo } else { strip.mute };
    let key = format!("{}-{}", id, if solo { "solo" } else { "mute" });
    let theme = this.theme;
    badge(
        if solo { "S" } else { "M" },
        active,
        if solo { theme.solo } else { theme.mute },
        theme,
    )
    .relative()
    .child(measure(this, key))
    .id(SharedString::from(format!("mix-toggle-{id}-{solo}")))
    .when(this.document_ready(), |div| {
        div.cursor_pointer()
            .hover(move |s| s.bg(rgb(theme.button_hover)))
    })
    .tooltip(move |_, cx| crate::ui::controls::tip(theme, if solo { "Solo" } else { "Mute" }, cx))
    .on_click(cx.listener(move |this, _, _, cx| {
        let mut values = crate::document::project_edit::MixValues::default();
        if solo {
            values.solo = Some(!active);
        } else {
            values.mute = Some(!active);
        }
        if this.document_ready() {
            this.select_mixer(&id);
            this.commit_mix(&id, instrument, values);
        }
        cx.stop_propagation();
        cx.notify();
    }))
}
