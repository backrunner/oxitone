use crate::plugin::panel::window::{ParameterFilter, PluginWindow};
use crate::ui::tokens::font;
use gpui::{prelude::*, *};
pub fn view(this: &PluginWindow, cx: &mut Context<PluginWindow>) -> Div {
    let theme = this.theme;
    let details = this.details.as_ref().unwrap();
    let mut filters = div().flex().items_center().gap_2();
    for (filter, label) in [
        (ParameterFilter::All, "All"),
        (ParameterFilter::Source, "In source"),
        (ParameterFilter::Automated, "Automated"),
    ] {
        filters = filters.child(
            theme
                .button(label, label)
                .when(this.filter == filter, |d| d.bg(rgb(theme.selected)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.filter = filter;
                    this.scroll.set_offset(point(px(0.), px(0.)));
                    cx.notify();
                })),
        );
    }
    filters = filters.child(div().flex_1()).child(
        theme
            .button("parameter-specs", "Specs")
            .when(this.parameter_specs, |d| d.bg(rgb(theme.selected)))
            .on_click(cx.listener(|this, _, _, cx| {
                this.parameter_specs = !this.parameter_specs;
                cx.notify();
            })),
    );
    let owner_entity = this.owner.upgrade();
    let mut grid = div().flex().flex_col();
    let mut count = 0;
    for p in details.parameters.iter().filter(|p| match this.filter {
        ParameterFilter::All => true,
        ParameterFilter::Source => p.explicit,
        ParameterFilter::Automated => !p.automation.is_empty(),
    }) {
        count += 1;
        let p_auto = p.clone();
        let target_auto = this.target.clone();
        let can_automate = owner_entity.as_ref().is_some_and(|owner| {
            let owner = owner.read(cx);
            owner.document_ready()
                && owner
                    .parameter_automation_operation(&this.target, p)
                    .is_some()
        });
        let row = div()
            .w_full()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(crate::ui::parameter_view::row(
                        p,
                        theme,
                        this.parameter_specs,
                    )),
            )
            .when(can_automate, |d| {
                let p_btn = p_auto.clone();
                let target_btn = target_auto.clone();
                d.child(
                    theme
                        .ghost(
                            format!(
                                "automate-param-{}-{}",
                                if p.host { "h" } else { "p" },
                                p.spec.id
                            ),
                            if p.automation.is_empty() {
                                "+ Auto"
                            } else {
                                "+ Clip"
                            },
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.focus(window, cx);
                            let _ = this.owner.update(cx, |owner, cx| {
                                owner.automate_plugin_parameter(&target_btn, &p_btn);
                                cx.notify();
                            });
                        })),
                )
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, window, cx| {
                    if !can_automate {
                        return;
                    }
                    this.focus(window, cx);
                    let _ = this.owner.update(cx, |owner, cx| {
                        owner.automate_plugin_parameter(&target_auto, &p_auto);
                        cx.notify();
                    });
                    cx.stop_propagation();
                }),
            );
        grid = grid.child(row);
    }
    div()
        .p_3()
        .flex()
        .flex_col()
        .gap_3()
        .child(filters)
        .child(grid)
        .when(count == 0, |d| {
            d.child(
                div()
                    .p_4()
                    .text_size(px(font::TITLE))
                    .text_color(rgb(theme.muted))
                    .child("No parameters in this view"),
            )
        })
}
