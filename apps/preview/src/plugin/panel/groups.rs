//! Responsive panel cards and progressive disclosure, separate from panel navigation.
use crate::ui::tokens::{font, radius};
use crate::{
    plugin::layout::model::{Control, Group},
    plugin::layout::synth::visibility as synth,
    plugin::panel::window::PluginWindow,
};
use gpui::{prelude::*, *};

pub fn view(
    this: &PluginWindow,
    groups: &[Group],
    width: f32,
    cx: &mut Context<PluginWindow>,
) -> Div {
    let t = this.theme;
    let details = this.details.as_ref().unwrap();
    let key = (
        details.info.descriptor.plugin_id.clone(),
        details.info.descriptor.plugin_version.clone(),
    );
    let builtin = !this.project.panels.layouts.contains_key(&key);
    let synth = builtin && synth::bundled(details);
    let eq_row = builtin && details.info.descriptor.plugin_id == "oxitone.eq" && width >= 1040.;
    let group_width = if eq_row {
        (width - 64.) * 0.25
    } else if builtin && width >= 720. && groups.len() > 1 {
        (width - 48.) * 0.5
    } else {
        width - 40.
    };
    let mut cards = div().flex().flex_wrap().gap_2().items_start();
    for (group_index, group) in groups.iter().enumerate() {
        if synth && !synth::group_visible(details, &group.id) {
            continue;
        }
        let cols = group.columns.min(
            ((group_width - 18.) / if eq_row { 72. } else { 82. })
                .floor()
                .max(1.) as u32,
        );
        let expanded = this.expanded_groups.contains(&group.id);
        let mut control_theme = t;
        if synth && group.id == "oscB" {
            control_theme.accent = t.secondary;
        } else if builtin && details.info.descriptor.plugin_id == "oxitone.eq" {
            control_theme.accent = t.track(group_index + 1);
        }
        let mut rows = Vec::new();
        if synth && matches!(group.id.as_str(), "lfo3" | "lfo4") {
            rows.push(crate::plugin::plot::response_view::drawn_lfo(
                &group.id, details, t,
            ));
        }
        let mut cells = Vec::new();
        let mut extras = Vec::new();
        let mut choices = Vec::new();
        for original in &group.controls {
            if !original.visual() {
                let id = original.bindings()[0];
                if builtin
                    && ((!this.plots.is_empty()
                        && !crate::plugin::plot::effects::time::active_parameter(details, id))
                        || (synth && !synth::active(details, id)))
                {
                    continue;
                }
                if synth && synth::advanced(id) {
                    extras.push(original);
                    continue;
                }
            }
            let control = if synth && !original.visual() {
                synth::control(original)
            } else {
                original.clone()
            };
            if synth && group.id.starts_with("osc") && matches!(control, Control::Choice { .. }) {
                flush_row(&mut rows, &mut cells, cols);
                if let Some(p) = details
                    .parameters
                    .iter()
                    .find(|p| !p.host && p.spec.id == control.bindings()[0])
                {
                    choices.push(crate::plugin::controls::input::view(&control, p, this, cx));
                    if choices.len() == 2 {
                        flush_row(&mut rows, &mut choices, 2);
                    }
                }
                continue;
            }
            flush_row(&mut rows, &mut choices, 2);
            append(&control, this, cols, &mut rows, &mut cells, cx);
        }
        flush_row(&mut rows, &mut choices, 2);
        flush_row(&mut rows, &mut cells, cols);
        if !extras.is_empty() {
            let id = group.id.clone();
            let label = if id.starts_with("osc") {
                "Tuning & phase"
            } else if id.starts_with("route") {
                "Response curve"
            } else {
                "Curve & timing"
            };
            rows.push(
                div()
                    .mt_1()
                    .border_t_1()
                    .border_color(crate::app::preview::alpha(t.border, 0.5))
                    .child(
                        t.ghost(format!("details-{id}"), label)
                            .w_full()
                            .justify_between()
                            .h(px(28.))
                            .text_color(rgb(t.muted))
                            .child(crate::ui::icons::icon(
                                if expanded {
                                    crate::ui::icons::Icon::ChevronUp
                                } else {
                                    crate::ui::icons::Icon::ChevronDown
                                },
                                t.muted,
                            ))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.expanded_groups.remove(&id) {
                                    this.expanded_groups.insert(id.clone());
                                }
                                cx.notify();
                            })),
                    ),
            );
            if expanded {
                for control in extras {
                    append(control, this, cols, &mut rows, &mut cells, cx);
                }
                flush_row(&mut rows, &mut cells, cols);
            }
        }
        cards = cards.child(
            div()
                .flex_1()
                .flex_basis(px((cols as f32 * 82. + 18.).max((width - 48.) * 0.5)))
                .min_w(px(cols as f32 * 82. + 18.))
                .when(builtin, |d| {
                    d.flex_none()
                        .flex_basis(px(group_width))
                        .w(px(group_width))
                        .min_w_0()
                })
                .rounded(px(radius::LG))
                .bg(rgb(t.panel))
                .border_1()
                .border_color(crate::app::preview::alpha(t.border, 0.65))
                .child(
                    div()
                        .h(px(32.))
                        .px_3()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_size(px(font::SMALL))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(
                            div()
                                .w(px(3.))
                                .h(px(12.))
                                .rounded_full()
                                .bg(rgb(control_theme.accent)),
                        )
                        .child(group.title.clone()),
                )
                .child(div().px_2().pb_2().flex().flex_col().gap_1().children(rows)),
        );
    }
    cards
}

fn append(
    control: &Control,
    this: &PluginWindow,
    cols: u32,
    rows: &mut Vec<Div>,
    cells: &mut Vec<Div>,
    cx: &mut Context<PluginWindow>,
) {
    let details = this.details.as_ref().unwrap();
    if control.visual() {
        flush_row(rows, cells, cols);
        let mut visual_theme = this.theme;
        if matches!(control, Control::Oscillator { position, .. } if position.starts_with("oscB."))
        {
            visual_theme.accent = this.theme.secondary;
            visual_theme.secondary = this.theme.accent;
        }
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
        let visual = crate::plugin::plot::visuals::view(
            control,
            details,
            visual_theme,
            this.project.snapshot.sample_rate as f64,
            this.stacked_waveforms,
        );
        rows.push(if let Control::Oscillator { position, .. } = control {
            crate::plugin::controls::input::waveform(visual, position, this, cx)
        } else if let Control::FilterResponse {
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
        });
    } else if let Some(parameter) = details
        .parameters
        .iter()
        .find(|p| !p.host && p.spec.id == control.bindings()[0])
    {
        let cell = crate::plugin::controls::input::view(control, parameter, this, cx);
        if matches!(control, Control::Choice { .. } | Control::Fader { .. }) {
            flush_row(rows, cells, cols);
            rows.push(cell);
        } else {
            cells.push(cell);
            if cells.len() == cols as usize {
                flush_row(rows, cells, cols);
            }
        }
    }
}

fn flush_row(rows: &mut Vec<Div>, cells: &mut Vec<Div>, _columns: u32) {
    if cells.is_empty() {
        return;
    }
    let mut row = div().w_full().flex().gap_2();
    for cell in cells.drain(..) {
        row = row.child(div().flex_1().min_w_0().child(cell));
    }
    rows.push(row);
}
