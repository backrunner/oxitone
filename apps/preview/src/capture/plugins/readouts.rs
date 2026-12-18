//! Compare the actual on-screen control columns with single-line system text.
use crate::{
    plugin::{controls::render, layout::model::Control, panel::window::PluginWindow},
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
            let caption = crate::plugin::panel::sections::caption(&group.title);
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
            let value = render::value(p);
            let face = font(theme::UI_FONT);
            let available = area.size.width - px(16.);
            let needed = width(label, &face, sizes::CAPTION, window)
                + width(&value, &face, sizes::CAPTION, window);
            if needed > available {
                eprintln!("Control text overflow · {parameter} · {label:?} + {value:?} needs {needed:?}, available {available:?}");
            }
            continue;
        }
        if let Control::Choice { options, .. } = control {
            let value = options
                .iter()
                .find(|v| v.value == p.value)
                .map_or_else(|| render::value(p), |option| option.label.clone());
            // The ghost button reserves two insets, three gaps, a chevron, and in the
            // oscillator bank, another gap and a miniature waveform when enabled.
            let wave = parameter.starts_with("osc")
                && this.oscillators().inline_wave
                && (parameter.ends_with(".wavetable")
                    || parameter.ends_with(".morphTo")
                    || (parameter.ends_with(".bank") && p.value > 0.));
            let available = area.size.width - px(16. + 12. + 16. + if wave { 30. } else { 0. });
            let needed = width(label, &labels, sizes::CAPTION, window)
                + width(&value, &labels, sizes::SMALL, window);
            if needed > available {
                eprintln!("Control text overflow · {parameter} · {label:?} + {value:?} needs {needed:?}, available {available:?}");
            }
            choices += 1;
            continue;
        }
        let value = if matches!(control, Control::Toggle { .. }) {
            if p.value >= 0.5 { "On" } else { "Off" }.to_owned()
        } else {
            render::value(p)
        };
        for (text, face, inset) in [
            (label, &labels, 0.),
            (value.as_str(), &values, render::VALUE_INSET),
        ] {
            let available = area.size.width - px(2. * (inset + render::CELL_INSET));
            let needed = width(text, face, sizes::SMALL, window);
            if needed > available {
                eprintln!(
                    "Control text overflow · {parameter} · {text:?} needs {needed:?}, available {available:?}"
                );
            }
        }
    }
    eprintln!("Control text measured · {count} controls · {choices} choices");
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
