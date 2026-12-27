//! A labeled reference line shares the graph gesture path with the parameter dial.
use crate::{
    app::preview::alpha,
    plugin::{
        panel::window::PluginWindow,
        plot::graph::handle::{self, Axis, Handle},
    },
    ui::{theme::numeric_font, tokens::font},
};
use gpui::{prelude::*, *};

use super::plot_area::PlotArea;

impl PlotArea {
    pub fn reference(
        self,
        this: &PluginWindow,
        cx: &Context<PluginWindow>,
        axis: Axis,
        value: f64,
        label: String,
        height: f32,
    ) -> Div {
        let t = this.screen_theme();
        let y = (1. - axis.range.fraction(value)) as f32;
        let color = t.gold;
        let out = !(0. ..=1.).contains(&y);
        let enabled = this.owner.upgrade().is_some_and(|owner| {
            let owner = owner.read(cx);
            owner.document_ready() && owner.plugin_configuration_target(&this.target).is_some()
        });
        let h = Handle {
            label: label.clone(),
            position: (1., y),
            color: 1,
            x: None,
            y: Some(axis),
            auxiliary: None,
        };
        let key = h.key();
        let area_key = format!("graph-area:{key}");
        let measured = this.parameter_bounds.clone();
        let layout = measured.clone();
        let caption = if out {
            format!("{} {label}", if y < 0. { "↑" } else { "↓" })
        } else {
            label
        };
        let line = div()
            .id(SharedString::from(key.clone()))
            .absolute()
            .left_0()
            .right(px(-self.right))
            .top(relative(y.clamp(0., 1.)))
            .mt(px(-10.))
            .h(px(20.))
            .flex()
            .items_center()
            .when(!out, |d| {
                d.child(div().flex_1().h(px(1.)).bg(alpha(color, 0.85)))
            })
            .when(out, |d| d.justify_end())
            .child(
                div()
                    .w(px(self.right))
                    .pl_1()
                    .text_size(px(font::CAPTION))
                    .font(numeric_font(FontWeight::SEMIBOLD))
                    .text_color(rgb(color))
                    .child(caption),
            )
            .child(
                canvas(
                    move |b, _, _| {
                        measured.borrow_mut().insert(key.clone(), b);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .when(enabled, |d| {
                d.cursor(CursorStyle::ResizeUpDown)
                    .hover(move |s| s.bg(alpha(color, 0.07)))
                    .tooltip(move |_, cx| {
                        crate::ui::controls::tip(
                            t,
                            "Drag vertically · Shift for fine adjustment · Double-click to reset",
                            cx,
                        )
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, e, window, cx| {
                            let area = this
                                .parameter_bounds
                                .borrow()
                                .get(&format!("graph-area:{}", h.key()))
                                .copied();
                            if let Some(b) = area {
                                handle::begin(this, &h, b, e, window, cx);
                                cx.stop_propagation();
                            }
                        }),
                    )
            });
        self.overlay().child(
            div()
                .relative()
                .h(relative(height))
                .w_full()
                .child(
                    canvas(
                        move |b, _, _| {
                            layout.borrow_mut().insert(area_key.clone(), b);
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                )
                .child(line),
        )
    }
}
