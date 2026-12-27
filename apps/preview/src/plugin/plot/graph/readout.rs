//! Selected graph values share the exact source parameter model used by the auxiliary knobs.
use crate::ui::tokens::font;
use crate::{plugin::panel::window::PluginWindow, plugin::plot::graph::handle::Handle};
use gpui::{prelude::*, *};

pub(crate) fn hint(handles: &[Handle]) -> &'static str {
    match handles
        .iter()
        .find_map(|h| h.auxiliary.as_ref())
        .map(|axis| axis.parameter.as_str())
    {
        Some("kneeDb") => "Drag · Option for knee · Shift for precision · Double-click to reset",
        Some("character") => {
            "Drag · Option for character · Shift for precision · Double-click to reset"
        }
        Some(_) => "Drag · Option for Q · Shift for precision · Double-click to reset",
        None => "Drag · Shift for precision · Double-click to reset",
    }
}

pub fn view(handles: &[Handle], this: &PluginWindow) -> Option<Div> {
    let handle = handles
        .iter()
        .find(|h| Some(h.key().as_str()) == this.graph_selected.as_deref())?;
    let mut row = div().min_w_0().flex().items_center().gap_2().child(
        div()
            .text_color(rgb(this.screen_theme().track(handle.color)))
            .font_weight(FontWeight::SEMIBOLD)
            .child(handle.label.clone()),
    );
    if let Some(details) = &this.details {
        let short = this.width < 720. || this.plots.len() > 1;
        for axis in [&handle.x, &handle.y, &handle.auxiliary]
            .into_iter()
            .flatten()
        {
            if let Some(p) = details
                .parameters
                .iter()
                .find(|p| !p.host && p.spec.id == axis.parameter)
            {
                let label = if short {
                    if p.spec.id.ends_with(".q") {
                        "Q"
                    } else {
                        ""
                    }
                } else {
                    &p.spec.label
                };
                row = row.child(
                    div()
                        .flex()
                        .gap_1()
                        .child(
                            div()
                                .text_color(rgb(this.screen_theme().muted))
                                .child(label.to_string()),
                        )
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .child(crate::plugin::controls::render::value(p)),
                        ),
                );
            }
        }
    }
    Some(
        row.text_size(px(font::CAPTION))
            .whitespace_nowrap()
            .overflow_hidden(),
    )
}
