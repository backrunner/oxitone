//! Eight direct source positions, in the same row used to choose a pair of basic cycles.
use crate::{
    app::preview::alpha,
    plugin::{
        layout::{
            model::{Control, Group},
            synth::visibility,
        },
        panel::window::PluginWindow,
        plot::{visuals::trace, wave_source::WaveSource},
    },
    ui::controls::tip,
};
use gpui::{prelude::*, *};
use std::rc::Rc;

const STEPS: usize = 8;

fn step(index: usize, position: f64) -> (f64, f32) {
    let last = (STEPS - 1) as f64;
    let offset = (index as f64 - position.clamp(0., 1.) * last).abs();
    (index as f64 / last, (1. - offset).max(0.) as f32)
}

pub fn view(
    control: &Control,
    group: &Group,
    this: &PluginWindow,
    cx: &mut Context<PluginWindow>,
) -> Option<Div> {
    let Control::Fader { parameter: id, .. } = control else {
        return None;
    };
    let osc = id.strip_suffix(".position")?;
    let details = this.details.as_ref()?;
    if visibility::active(details, &format!("{osc}.wavetable")) {
        return None;
    }
    let source = group
        .controls
        .iter()
        .find_map(|c| WaveSource::new(c, details))?;
    let parameter = Rc::new(
        details
            .parameters
            .iter()
            .find(|p| !p.host && p.spec.id == *id)?
            .clone(),
    );
    let enabled = this.owner.upgrade().is_some_and(|owner| {
        let owner = owner.read(cx);
        owner.document_ready() && owner.plugin_configuration_target(&this.target).is_some()
    });
    let theme = this.oscillator_theme(id);
    let mut row = div().w_full().flex().py_1();
    for i in 0..STEPS {
        let (position, weight) = step(i, parameter.value);
        let samples = source.cycle(position as f32);
        let color = if weight > 0. {
            theme.accent
        } else {
            theme.muted
        };
        let bounds = this.parameter_bounds.clone();
        let key = format!("slice:{id}:{i}");
        let p = parameter.clone();
        let target = this.target.clone();
        let identity = this.identity.clone();
        row = row.child(
            theme
                .ghost(key.clone(), "")
                .flex_1()
                .min_w_0()
                .h(px(32.))
                .px_1()
                .bg(rgb(theme.inset))
                .rounded_none()
                .border_b_2()
                .border_color(alpha(theme.accent, weight * 0.85))
                .when(weight > 0., |d| {
                    d.bg(alpha(theme.accent, 0.05 + weight * 0.15))
                })
                .when(!enabled, |d| d.cursor_default())
                .relative()
                .child(
                    canvas(
                        move |area, _, _| {
                            bounds.borrow_mut().insert(key.clone(), area);
                        },
                        move |at, _, window, _| {
                            trace(
                                at,
                                samples.iter().enumerate().step_by(4).map(|(j, value)| {
                                    (
                                        0.13 + j as f32 / 256. * 0.74,
                                        0.5 - value.clamp(-1., 1.) * 0.32,
                                    )
                                }),
                                rgb(color).into(),
                                1.3,
                                window,
                            );
                        },
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                )
                .tooltip(move |_, cx| tip(theme, format!("Position {:.1}%", position * 100.), cx))
                .on_click(cx.listener(move |this, _, window, cx| {
                    if !enabled {
                        return;
                    }
                    this.focus(window, cx);
                    this.choice_open = None;
                    let _ = this.owner.update(cx, |owner, cx| {
                        owner.set_plugin_parameter(&target, &identity, &p, position);
                        cx.notify();
                    });
                    cx.notify();
                })),
        );
    }
    Some(row)
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/controls/position_strip.rs"]
mod tests;
