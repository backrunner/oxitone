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

/// Keep the tooltip's complete explanation. On the screen every number,
/// unit and phrase must fit as a whole, even between size breakpoints.
fn phrases(detail: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(detail), |s| s.rsplit_once(" · ").map(|(head, _)| head))
        .filter(|s| !s.is_empty())
}

pub(crate) fn caption(detail: String, color: u32) -> Div {
    div().w_full().h(px(14.)).child(
        canvas(
            |_, _, _| {},
            move |at, _, window, cx| {
                for text in phrases(&detail) {
                    let line = super::labels::shape(text, color, window);
                    if line.width <= at.size.width {
                        let _ = line.paint(
                            at.origin,
                            at.size.height,
                            TextAlign::Left,
                            None,
                            window,
                            cx,
                        );
                        break;
                    }
                }
            },
        )
        .size_full(),
    )
}

pub fn view(handles: &[Handle], this: &PluginWindow) -> Option<Div> {
    let selected = this.graph_selected.as_deref()?;
    let handle = handles.iter().find(|h| h.key() == selected)?;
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
                        .when(!label.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_color(rgb(this.screen_theme().muted))
                                    .child(label.to_string()),
                            )
                        })
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .child(p.display_value()),
                        ),
                );
            }
        }
    }
    let bounds = |key: &'static str| {
        let areas = this.parameter_bounds.clone();
        canvas(
            move |area, _, _| {
                areas.borrow_mut().insert(key.into(), area);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    };
    Some(
        div()
            .relative()
            .flex()
            .overflow_hidden()
            .child(bounds("graph-value-slot"))
            .child(
                row.relative()
                    .flex_shrink_0()
                    .text_size(px(font::CAPTION))
                    .whitespace_nowrap()
                    .child(bounds("graph-values")),
            ),
    )
}

#[cfg(test)]
#[path = "../../../../tests/unit/plugin/plot/graph/readout.rs"]
mod tests;
