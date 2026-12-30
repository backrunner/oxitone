//! Large response surfaces with calibrated axes and direct parameter handles.
use super::companion::{self, Companion};
use crate::plugin::{
    panel::window::PluginWindow,
    plot::dispatch::{Diagram, Plot},
};
use crate::ui::tokens::font;
use gpui::{prelude::*, *};

fn display_layout(
    this: &PluginWindow,
    width: f32,
    tape: bool,
) -> (super::navigation::Layout, Option<Companion>) {
    let companion = this
        .identity()
        .zip(this.details.as_ref())
        .and_then(|(_, d)| Companion::for_plugin(&d.info.descriptor.plugin_id));
    let layout = super::navigation::Layout::new(width, this.plots.len(), tape, this.compact_plot)
        .with_companion(width, companion.is_some());
    (layout, companion.filter(|_| layout.companion))
}

pub(crate) fn has_companion(this: &PluginWindow) -> bool {
    display_layout(
        this,
        this.width,
        this.device == crate::plugin::appearance::Device::Tape,
    )
    .0
    .companion
}

pub fn view(this: &PluginWindow, width: f32, cx: &mut Context<PluginWindow>) -> Div {
    let theme = this.screen_theme();
    let plots = &this.plots;
    let editable = this.editable;
    let tape = this.device == crate::plugin::appearance::Device::Tape;
    // At desktop width all four dynamic bands share a row above Timing & output.
    let dynamic_bands = width >= crate::plugin::panel::fit::WIDE
        && this.sections().is_none()
        && this
            .details
            .as_ref()
            .is_some_and(|d| d.info.descriptor.plugin_id == "oxitone.dynamic-eq");
    let (layout, companion) = display_layout(this, width, tape);
    let columns = layout.columns;
    let key_row = !layout.narrow && plots.iter().any(has_legend);
    let keyboard_row = !layout.narrow
        && plots
            .iter()
            .any(|p| matches!(p.diagram, Diagram::Sample { .. }));
    let compact_eq = layout.narrow
        && this
            .panel
            .as_ref()
            .is_some_and(|p| matches!(p.plugin_id.as_str(), "oxitone.eq" | "oxitone.dynamic-eq"));
    let mut row = div()
        .w_full()
        .flex()
        .flex_wrap()
        .flex_grow(1.)
        .flex_shrink_0()
        .px(px(display_gap(layout.narrow)))
        .when(this.identity().is_none(), |d| d.px_0().bg(rgb(theme.scope)));
    let rack = tape && !layout.narrow;
    let mut response = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .flex_basis(relative(0.43));
    if tape && layout.visible(0) {
        let deck = super::tape::view(this, layout, editable, cx);
        row = row.child(display(this, deck, layout).when(rack, |d| d.flex_basis(relative(0.57))));
    }
    for (index, plot) in plots.iter().enumerate() {
        if !layout.visible(index + usize::from(tape)) {
            continue;
        }
        let tall = matches!(
            plot.diagram,
            super::dispatch::Diagram::Stereo | super::dispatch::Diagram::Pads
        );
        let (preferred, minimum) = match (layout.narrow, tall) {
            (true, _) if plot.diagram == Diagram::KitTone => (126., 100.),
            (true, _) if this.device == crate::plugin::appearance::Device::Pads => (202., 146.),
            (true, _)
                if this
                    .panel
                    .as_ref()
                    .is_some_and(|p| p.plugin_id == "oxitone.additive") =>
            {
                (158., 106.)
            }
            (true, _)
                if this.device == crate::plugin::appearance::Device::Noise
                    && this.page == "motion" =>
            {
                (158., 112.)
            }
            (true, true) => (202., 158.),
            (true, false) if compact_eq => (158., 158.),
            (true, false) => (158., 128.),
            _ if plot.diagram == Diagram::KitTone => (118., 100.),
            _ if this.page == "modulation" => (158., 108.),
            _ if rack => (126., 106.),
            _ if dynamic_bands => (150., 128.),
            _ if columns == 1 || plots.len() == 1 => (252., 138.),
            _ => (208., 128.),
        };
        let meter = this.output_available() && index == 0;
        let right = if meter { 40. } else { 18. };
        let chart = div()
            .relative()
            .w_full()
            .flex_grow(1.)
            .flex_shrink_0()
            .h(px(this.plot_height(preferred, minimum)))
            .child(super::surfaces::chart(this, index, meter, theme, cx))
            .child(
                div()
                    .absolute()
                    .left(px(40.))
                    .right(px(right))
                    .top(px(18.))
                    .bottom(px(30.))
                    .child(
                        if let Some(map) = plot
                            .keyboard
                            .as_deref()
                            .filter(|m| !m.assignment.is_empty())
                        {
                            super::graph::keyboard::overlay(map, &plot.regions, this, cx)
                        } else {
                            super::graph::handle::overlay(&plot.handles, this, cx)
                        },
                    ),
            );
        let values = super::graph::readout::view(&plot.handles, this);
        // At compact sizes the selected node and its units need the space
        // normally occupied by the chart title. Leave the plot itself still.
        let tight = width < 420. || (meter && width / (layout.columns as f32) < 520.);
        let title = (values.is_none() || !tight).then(|| plot.title.clone());
        let caption = values
            .unwrap_or_else(|| super::graph::readout::caption(plot.detail.clone(), theme.muted));
        let caption = div()
            .flex()
            .items_center()
            .child(div().flex_1().min_w_0().child(caption))
            .when(meter, |d| d.child(super::graph::monitor::toggle(this, cx)));
        let help = if editable && !plot.handles.is_empty() {
            format!(
                "Source · {}\n{}\n{}",
                plot.title,
                plot.detail,
                super::graph::readout::hint(&plot.handles)
            )
        } else {
            format!("Source · {}", plot.detail)
        };
        let part = div()
            .size_full()
            .flex_grow(1.)
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                layout
                    .heading(title, caption, this, cx)
                    .id(SharedString::from(format!("plot-heading-{index}")))
                    .tooltip(move |_, cx| crate::ui::controls::tip(theme, help.clone(), cx)),
            )
            .child(chart)
            .children(match plot.diagram {
                Diagram::Sample { root } => {
                    Some(super::graph::sample::keys(this, root, editable, cx))
                }
                _ if keyboard_row => Some(div().h(px(35.))),
                _ => None,
            })
            .when(plot.diagram == Diagram::KitTone, |d| {
                d.child(super::graph::kit::view(this, editable, cx))
            })
            .children(legend(plot, theme, key_row));
        let display = display(this, part, layout);
        if rack {
            response = response.child(display);
        } else {
            row = row.child(display);
        }
    }
    if rack {
        row = row.child(response);
    }
    if let Some(kind) = companion {
        row = row.child(display(
            this,
            companion::view(kind, this, layout, cx),
            layout,
        ));
    }
    row
}

fn display_gap(narrow: bool) -> f32 {
    if narrow {
        3.
    } else {
        5.
    }
}

/// One plot per display. The cell owns the gutters, so columns still divide the full width.
fn display(this: &PluginWindow, content: Div, layout: super::navigation::Layout) -> Div {
    let cell = div()
        .flex_1()
        .min_w_0()
        .flex_basis(relative(1. / layout.columns as f32))
        .flex()
        .flex_col();
    let Some(identity) = this.identity() else {
        return cell.child(content);
    };
    let glass = this.screen_theme();
    cell.p(px(display_gap(layout.narrow))).child(
        crate::plugin::skin::screen::screen(identity, glass.scope, this.theme.dark)
            .flex_grow(1.)
            .flex()
            .flex_col()
            .text_color(rgb(glass.text))
            .child(content),
    )
}

/// Only keys needed to distinguish multiple traces get a legend. In the EQ
/// the numbered handles already pair each curve with its section below.
fn has_legend(plot: &Plot) -> bool {
    (plot.diagram != Diagram::Equalizer || plot.traces.len() == 2)
        && plot.traces.iter().filter(|t| !t.label.is_empty()).count() >= 2
}

fn legend(plot: &Plot, theme: crate::ui::theme::Theme, key_row: bool) -> Option<Div> {
    if !has_legend(plot) {
        return key_row.then(|| div().h(px(24.)).flex_shrink_0());
    }
    let mut legend = div()
        .min_h(px(24.))
        .flex_shrink_0()
        .px_3()
        .pb_2()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x_3();
    for trace in plot.traces.iter().filter(|t| !t.label.is_empty()) {
        legend = legend.child(
            div()
                .flex()
                .gap_1()
                .items_center()
                .child(div().w(px(11.)).h(px(2.)).bg(rgb(theme.track(trace.color))))
                .child(
                    div()
                        .text_size(px(font::CAPTION))
                        .text_color(rgb(theme.muted))
                        .child(trace.label.clone()),
                ),
        );
    }
    Some(legend)
}
