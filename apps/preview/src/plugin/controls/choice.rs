//! Compact enum picker. Only the open picker reveals alternatives and waveform previews.
use crate::ui::tokens::{font, radius};
use crate::{
    plugin::details::ParameterDetail,
    plugin::layout::model::{Choice, Control},
    plugin::panel::window::PluginWindow,
    ui::icons::{icon, Icon},
};
use gpui::{prelude::*, *};

pub fn view(
    control: &Control,
    options: &[Choice],
    parameter: &ParameterDetail,
    this: &PluginWindow,
    enabled: bool,
    cx: &mut Context<PluginWindow>,
) -> Div {
    let t = this.oscillator_theme(&parameter.spec.id);
    let id = parameter.spec.id.clone();
    let open = this.choice_open.as_ref() == Some(&id);
    let selected = options
        .iter()
        .find(|o| o.value == parameter.value)
        .map_or_else(
            || crate::plugin::controls::render::value(parameter),
            |o| o.label.clone(),
        );
    let selected_page = options
        .iter()
        .position(|o| o.value == parameter.value)
        .unwrap_or_default()
        / super::oscillator_picker::PAGE;
    let mut button = t
        .ghost(format!("select-{id}"), "")
        .w_full()
        .h(px(32.))
        .px_2()
        .gap_1()
        .justify_start()
        .bg(rgb(t.inset))
        .rounded(px(radius::XS))
        .child(
            div()
                .text_color(rgb(t.muted))
                .text_size(px(font::CAPTION))
                .child(control.label().unwrap_or(&parameter.spec.label).to_owned()),
        );
    button = button.child(div().flex_1());
    if let Some(preview) = preview(this, &id, parameter.value) {
        // Pair the shape and its complete name even in the three-oscillator layout.
        if !id.starts_with("osc") || this.oscillators().inline_wave {
            button = button.child(preview.w(px(26.)).h(px(18.)));
        }
    }
    let p_auto = parameter.clone();
    let target_auto = this.target.clone();
    let automatable = this.owner.upgrade().is_some_and(|owner| {
        let owner = owner.read(cx);
        owner.document_ready()
            && owner
                .parameter_automation_operation(&this.target, parameter)
                .is_some()
    });
    button = button
        .child(
            div()
                .truncate()
                .when(!parameter.automation.is_empty(), |d| {
                    d.text_color(rgb(t.gold))
                })
                .child(selected),
        )
        .child(icon(
            if open {
                Icon::ChevronUp
            } else {
                Icon::ChevronDown
            },
            t.muted,
        ))
        .on_click(cx.listener(move |this, _, window, cx| {
            this.focus(window, cx);
            this.choice_page = selected_page;
            if let Some(area) = this.parameter_bounds.borrow().get(&format!("plugin:{id}")) {
                this.choice_origin = area.bottom_left() + point(px(0.), px(3.));
            }
            this.choice_open = if open { None } else { Some(id.clone()) };
            cx.notify();
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, _, window, cx| {
                if !automatable {
                    return;
                }
                this.focus(window, cx);
                this.choice_open = None;
                let _ = this.owner.update(cx, |owner, cx| {
                    owner.automate_plugin_parameter(&target_auto, &p_auto);
                    cx.notify();
                });
                cx.stop_propagation();
            }),
        );
    let root = div()
        .w_full()
        .py_1()
        .when(this.small_panel(), |d| d.py(px(2.)))
        .child(crate::plugin::controls::input::record(
            button, parameter, this,
        ));
    if !open || super::oscillator_picker::owns(this, &parameter.spec.id) {
        return root;
    }
    if matches!(
        this.device,
        crate::plugin::appearance::Device::External | crate::plugin::appearance::Device::Wave
    ) {
        root.child(tiles(options, parameter, this, enabled, cx))
    } else {
        root.child(super::menu::view(options, parameter, this, enabled, cx))
    }
}

pub(super) fn tiles(
    options: &[Choice],
    parameter: &ParameterDetail,
    this: &PluginWindow,
    enabled: bool,
    cx: &mut Context<PluginWindow>,
) -> Div {
    let t = this.oscillator_theme(&parameter.spec.id);
    let in_display = super::oscillator_picker::owns(this, &parameter.spec.id);
    let layout = this.oscillators();
    let short = in_display && layout.tile < 48.;
    let mut choices = div()
        .mt_1()
        .p_1()
        .flex()
        .flex_wrap()
        .gap_1()
        .rounded(px(radius::MD))
        .bg(rgb(t.bg));
    for option in options {
        let p = parameter.clone();
        let target = this.target.clone();
        let identity = this.identity.clone();
        let value = option.value;
        let bounds = this.parameter_bounds.clone();
        let key = format!("choice:{}:{value}", p.spec.id);
        let mut tile = t
            .tool(
                format!("choice-{}-{value}", p.spec.id),
                "",
                value == p.value,
            )
            .flex_1()
            .min_w(px(84.))
            .when(in_display, |tile| tile.min_w_0().flex_basis(relative(0.31)))
            .h(px(30.))
            .gap_2()
            .px_2()
            .relative()
            .child(
                canvas(
                    move |area, _, _| {
                        bounds.borrow_mut().insert(key.clone(), area);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            );
        if let Some(preview) = preview(this, &p.spec.id, value) {
            tile = tile
                .h(px(48.))
                .flex_col()
                .gap_1()
                .text_size(px(font::CAPTION))
                .p_1()
                .child(preview.w_full().h(px(if short { 11. } else { 20. })));
        }
        choices = choices.child(
            tile.when(in_display, |tile| {
                tile.h(px(layout.tile))
                    .p_1()
                    .text_size(px(font::SMALL))
                    .when(short, |d| {
                        d.gap(px(1.)).p(px(1.)).text_size(px(font::CAPTION))
                    })
            })
            .child(div().truncate().child(option.label.clone()))
            .when(!enabled, |d| d.cursor_default())
            .on_click(cx.listener(move |this, _, window, cx| {
                if !enabled {
                    return;
                }
                this.focus(window, cx);
                this.choice_open = None;
                let _ = this.owner.update(cx, |owner, cx| {
                    owner.set_plugin_parameter(&target, &identity, &p, value);
                    cx.notify();
                });
                cx.notify();
            })),
        );
    }
    choices
}

fn preview(this: &PluginWindow, id: &str, value: f64) -> Option<Div> {
    let details = this.details.as_ref()?;
    if !crate::plugin::layout::synth::visibility::bundled(details) {
        return None;
    }
    let samples: Vec<f32> = if id.ends_with(".wavetable") || id.ends_with(".morphTo") {
        oxitone_instruments::wavetable::preview_cycle(
            0,
            value as usize,
            value as usize,
            0.,
            0.,
            0,
            0.,
        )
        .to_vec()
    } else if id.ends_with(".bank") && value > 0. {
        oxitone_instruments::wavetable::preview_cycle(value as usize, 0, 0, 0.5, 0., 0, 0.).to_vec()
    } else if id == "sub.wave" {
        oxitone_instruments::wavetable::preview_sub_cycle(value as usize).to_vec()
    } else if id.ends_with(".shape") {
        (0..=64)
            .map(|i| {
                oxitone_instruments::wavetable::lfo_value(value as usize, i as f64 / 64.) as f32
            })
            .collect()
    } else {
        return None;
    };
    let color = if id.ends_with(".shape") {
        this.theme.tracks[2]
    } else {
        this.oscillator_theme(id).accent
    };
    Some(
        div().child(
            canvas(
                |_, _, _| {},
                move |at, _, window, _| {
                    crate::plugin::plot::visuals::trace(
                        at,
                        samples.iter().enumerate().map(|(i, v)| {
                            (
                                0.04 + i as f32 / (samples.len() - 1) as f32 * 0.92,
                                0.5 - v * 0.38,
                            )
                        }),
                        rgb(color).into(),
                        1.5,
                        window,
                    );
                },
            )
            .size_full(),
        ),
    )
}
