//! Arrange individual controls and interactive visualizations into rows of a panel card.
use super::window::PluginWindow;
use crate::plugin::{
    details::{ParameterDetail, PluginDetails},
    layout::model::Control,
};
use gpui::{prelude::*, *};

pub(super) fn binding<'a>(
    details: &'a PluginDetails,
    control: &Control,
) -> Option<&'a ParameterDetail> {
    let id = control.parameter()?;
    details
        .parameters
        .iter()
        .find(|p| !p.host && p.spec.id == id)
}

pub(super) fn append(
    control: &Control,
    this: &PluginWindow,
    cols: u32,
    rows: &mut Vec<Div>,
    cells: &mut Vec<Div>,
    cx: &mut Context<PluginWindow>,
) {
    let details = this.details.as_ref().unwrap();
    if control.visual() {
        flush_row(rows, cells);
        let visual_theme = match control {
            Control::Oscillator { position, .. } => this.oscillator_screen(position),
            _ => this.screen_theme(),
        };
        if let Control::Envelope {
            attack,
            decay,
            sustain,
            release,
            ..
        } = control
        {
            rows.push(crate::plugin::plot::envelope::view::view(
                [attack, decay, sustain, release],
                this,
                visual_theme,
                cx,
            ));
            return;
        }
        if let Control::Oscillator { position, .. } = control {
            let source =
                crate::plugin::plot::wave_source::WaveSource::new(control, details).unwrap();
            let visual = crate::plugin::plot::wave_view::oscillator(
                this,
                position,
                source,
                visual_theme,
                cx,
            );
            rows.push(crate::plugin::controls::input::horizontal_surface(
                visual, position, this, cx,
            ));
            return;
        }
        let visual = crate::plugin::plot::visuals::view(
            control,
            details,
            visual_theme,
            this.project.snapshot.sample_rate as f64,
        );
        rows.push(
            if let Control::FilterResponse {
                mode,
                cutoff,
                resonance,
                ..
            } = control
            {
                crate::plugin::plot::response_view::interactive_filter(
                    visual, mode, cutoff, resonance, this, cx,
                )
            } else {
                visual
            },
        );
    } else if let Some(parameter) = binding(details, control) {
        let cell = if matches!(control, Control::Readout { parameter, .. } if parameter == "tempoFactor")
            && this.device == crate::plugin::appearance::Device::Sample
        {
            crate::plugin::controls::input::record(
                div()
                    .h(px(102.))
                    .flex()
                    .items_center()
                    .child(super::paired::sync(this, this.panel_theme())),
                parameter,
                this,
            )
        } else {
            crate::plugin::controls::input::view(control, parameter, this, cx)
        };
        if matches!(control, Control::Choice { .. } | Control::Fader { .. }) {
            flush_row(rows, cells);
            rows.push(cell);
        } else {
            cells.push(cell);
            if cells.len() == cols as usize {
                flush_row(rows, cells);
            }
        }
    }
}

pub(super) fn flush_row(rows: &mut Vec<Div>, cells: &mut Vec<Div>) {
    if cells.is_empty() {
        return;
    }
    let mut row = div()
        .w_full()
        .flex()
        .gap_2()
        .when(cells.len() == 5, |d| d.gap_1());
    for cell in cells.drain(..) {
        row = row.child(div().flex_1().min_w_0().child(cell));
    }
    rows.push(row);
}
