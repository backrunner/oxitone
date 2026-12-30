//! Compare the actual on-screen control columns with single-line system text.
use crate::{
    plugin::{
        controls::render, details::ParameterDetail, layout::model::Control,
        panel::window::PluginWindow,
    },
    ui::{theme, tokens::font as sizes},
};
use gpui::*;

pub(super) fn measure(this: &PluginWindow, window: &Window) {
    let Some(layout) = &this.panel else { return };
    let Some(page) = layout.pages.iter().find(|p| p.id == this.page) else {
        return;
    };
    let Some(details) = &this.details else { return };
    let mut labels = font(theme::UI_FONT);
    labels.weight = FontWeight::MEDIUM;
    let values = theme::numeric_font(FontWeight::SEMIBOLD);
    let bounds = this.parameter_bounds.borrow();
    if let Some(page) = this.sections() {
        for (index, group) in page.groups.iter().enumerate() {
            let caption = if this.device == crate::plugin::appearance::Device::External {
                &group.title
            } else {
                crate::plugin::panel::sections::caption(&group.title)
            };
            let needed = width(caption, &labels, sizes::SMALL, window) + px(8.);
            let available = bounds[&format!("section-{index}")].size.width;
            if needed > available {
                eprintln!("Control text overflow · section {index} · {caption:?} needs {needed:?}, available {available:?}");
            }
        }
    }
    let synth = crate::plugin::layout::synth::visibility::bundled(details);
    let mut count = 0;
    let mut choices = 0;
    for source in page.groups.iter().flat_map(|g| &g.controls) {
        let adjusted;
        let control = if synth && !source.visual() {
            adjusted = crate::plugin::layout::synth::visibility::control(source);
            &adjusted
        } else {
            source
        };
        let (Control::Knob { parameter, .. }
        | Control::Toggle { parameter, .. }
        | Control::Choice { parameter, .. }
        | Control::Fader { parameter, .. }) = control
        else {
            continue;
        };
        let Some(area) = bounds.get(&format!("plugin:{parameter}")) else {
            continue;
        };
        let Some(p) = details
            .parameters
            .iter()
            .find(|p| !p.host && &p.spec.id == parameter)
        else {
            continue;
        };
        let label = control.label().unwrap_or(&p.spec.label);
        count += 1;
        if matches!(control, Control::Fader { .. }) {
            let value = widest_value(
                p,
                &theme::numeric_font(FontWeight::MEDIUM),
                sizes::SMALL,
                window,
            );
            let face = font(theme::UI_FONT);
            let available = area.size.width - px(16.);
            let needed = width(label, &face, sizes::SMALL, window)
                + width(
                    &value,
                    &theme::numeric_font(FontWeight::MEDIUM),
                    sizes::SMALL,
                    window,
                );
            if needed > available {
                eprintln!("Control text overflow · {parameter} · {label:?} + {value:?} needs {needed:?}, available {available:?}");
            }
            continue;
        }
        if let Control::Choice { options, .. } = control {
            if (2..=3).contains(&options.len())
                && this.choice_open.is_none()
                && bounds.contains_key(&format!("choice:{parameter}:{}", options[0].value))
            {
                for option in options {
                    let hit = bounds[&format!("choice:{parameter}:{}", option.value)];
                    let needed = width(&option.label, &values, sizes::SMALL, window) + px(8.);
                    assert!(
                        needed <= hit.size.width && hit.size.height >= px(28.),
                        "direct selector clipped · {parameter} · {} · {hit:?}",
                        option.label
                    );
                }
                choices += 1;
                continue;
            }
            // A closed picker must keep its geometry for every value, including
            // a bank that adds a miniature and a longer name than the default.
            let label_width = width(label, &labels, sizes::CAPTION, window);
            let mut widest = None;
            for option in options {
                let wave = synth
                    && if parameter.starts_with("osc") {
                        this.oscillators().inline_wave
                            && (parameter.ends_with(".wavetable")
                                || parameter.ends_with(".morphTo")
                                || (parameter.ends_with(".bank") && option.value > 0.))
                    } else {
                        parameter == "sub.wave" || parameter.ends_with(".shape")
                    };
                let needed = label_width
                    + width(&option.label, &labels, sizes::SMALL, window)
                    + px(16. + 12. + 16. + if wave { 30. } else { 0. });
                if widest.is_none_or(|(_, prior)| needed > prior) {
                    widest = Some((&option.label, needed));
                }
            }
            if let Some((value, needed)) = widest {
                let available = area.size.width;
                if needed > available {
                    eprintln!("Control text overflow · {parameter} · {label:?} + {value:?} needs {needed:?}, available {available:?}");
                }
            }
            choices += 1;
            continue;
        }
        let value = if matches!(control, Control::Toggle { .. }) {
            "Off".to_owned()
        } else {
            widest_value(p, &values, render::control_size(this.hero()), window)
        };
        for (text, face, inset) in [
            (label, &labels, 0.),
            (value.as_str(), &values, render::VALUE_INSET),
        ] {
            let available = area.size.width - px(2. * (inset + render::CELL_INSET));
            let needed = width(text, face, render::control_size(this.hero()), window);
            if needed > available {
                eprintln!(
                    "Control text overflow · {parameter} · {text:?} needs {needed:?}, available {available:?}"
                );
            }
        }
    }
    eprintln!("Control text measured · {count} controls · {choices} choices");
}

/// Check the full intrinsic line against the clipping slot, including Q and units.
pub(super) fn graph_values(state: &PluginWindow) -> bool {
    let areas = state.parameter_bounds.borrow();
    let Some(values) = areas.get("graph-values") else {
        return false;
    };
    let slot = areas["graph-value-slot"];
    if values.size.width <= px(0.) || values.right() > slot.right() + px(1.) {
        eprintln!("Control text overflow · graph values {values:?} in {slot:?}");
    } else {
        eprintln!(
            "Graph values visible · {} of {} pt",
            f32::from(values.size.width),
            f32::from(slot.size.width)
        );
    }
    true
}

// Include both endpoints and the changes in unit or precision that a drag can
// pass through. Only this private copy changes, never a document or live value.
fn widest_value(p: &ParameterDetail, face: &Font, size: f32, window: &Window) -> String {
    let mut probe = p.clone();
    let mut widest = p.display_value();
    let mut best = width(&widest, face, size, window);
    for value in [p.spec.min, p.spec.max, 0., 0.999, 9.99, 999.9, 1000.] {
        if !(p.spec.min..=p.spec.max).contains(&value) {
            continue;
        }
        probe.value = value;
        let text = probe.display_value();
        let needed = width(&text, face, size, window);
        if needed > best {
            widest = text;
            best = needed;
        }
    }
    widest
}

fn width(label: &str, face: &Font, size: f32, window: &Window) -> Pixels {
    let run = TextRun {
        len: label.len(),
        font: face.clone(),
        color: rgb(0).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(label.to_owned().into(), px(size), &[run], None)
        .width
}
