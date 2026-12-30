//! Align built-in modules on one console. Authored layouts retain their own groups and order.
use super::rows::{append, flush_row};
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
    let t = this.panel_theme();
    let details = this.details.as_ref().unwrap();
    let id = details.info.descriptor.plugin_id.as_str();
    if let [group] = groups {
        if id == "oxitone.pitch-shifter" {
            if let Some(controls) = super::pitch::view(this, group, width, cx) {
                return controls;
            }
        }
        if width >= super::fit::ROOMY {
            if let Some(controls) = super::paired::view(this, group, cx) {
                return controls;
            }
        }
    }
    let synth = synth::bundled(details);
    let scope = (id == "oxitone.oscilloscope")
        .then(|| crate::visualizer::Params::Details(details).i("syncMode", 0));
    let bands = matches!(id, "oxitone.eq" | "oxitone.dynamic-eq");
    let selected = this.visible_section();
    let four_across = width >= super::fit::WIDE
        && (bands
            || id == "oxitone.multiband-transient"
            || (id == "oxitone.drumkit" && groups[0].id == "master"));
    let trio = groups.len() == 3
        && if synth && groups[0].id == "oscA" {
            this.oscillators().three_across
        } else {
            width >= super::fit::WIDE
        };
    let columns = if selected.is_some() {
        1
    } else if four_across {
        4
    } else if trio {
        3
    } else if width >= 720. && groups.len() > 1 {
        2
    } else {
        1
    };
    let span = |group: &Group| {
        if four_across && selected.is_none() && id == "oxitone.drumkit" {
            // Three sets of three knobs plus four in the output section.
            if group.id == "mix" {
                19. / 64.
            } else {
                15. / 64.
            }
        } else {
            1. / columns as f32
        }
    };
    let tight = this.tight_rows();
    let omit_title = selected.is_some() || (tight && width < 720. && groups.len() == 1);
    let can_tuck = !omit_title
        && ((!synth && width >= 720.)
            || (synth && matches!(this.page.as_str(), "shaping" | "modulation")));
    let selectors: Vec<_> = groups
        .iter()
        .map(|group| can_tuck && super::selector::fits(group, details, width * span(group), cx))
        .collect();
    let env_heading =
        synth && !omit_title && this.page == "modulation" && width >= super::fit::WIDE;
    let title_height = if selectors.contains(&true) || env_heading {
        42.
    } else if tight {
        26.
    } else {
        32.
    };
    let mut modules = div().w_full().flex().flex_wrap();
    let mut column = 0;
    for (group_index, group) in groups.iter().enumerate() {
        if selected.is_some_and(|i| i != group_index)
            || (synth && !synth::group_visible(details, &group.id))
        {
            continue;
        }
        let remaining = !synth && group_index == groups.len() - 1 && column == 0;
        let span = if remaining { 1. } else { span(group) };
        let group_width = width * span;
        let cols = super::fit::dial_count(group, group_width, columns, synth, selected.is_some());
        let oscillator = synth && group.id.starts_with("osc");
        let pair_choices = oscillator
            || (synth && group.id == "filter2" && group_width >= 318.)
            || (!synth && this.small_panel())
            || (synth && this.page == "curves" && group_width >= 385.);

        let mut rows = Vec::new();
        if synth && matches!(group.id.as_str(), "lfo3" | "lfo4") {
            rows.push(crate::plugin::plot::drawn_lfo::view(&group.id, this, cx));
        }
        let mut cells = Vec::new();
        let mut extras = Vec::new();
        let mut choices = Vec::new();
        let mut selector = None;
        // Keep selector rows below the encoders so each bank shares the same baseline.
        let at_foot = |c: &&Control| !synth && matches!(c, Control::Choice { .. });
        let controls = group.controls.iter();
        for original in controls
            .clone()
            .filter(|c| !at_foot(c))
            .chain(controls.filter(at_foot))
        {
            if synth
                && group.id == "filter2"
                && original.visual()
                && !synth::active(details, "filter2.cutoff")
            {
                flush_row(&mut rows, &mut choices);
                rows.push(crate::plugin::controls::filter_path::view(this, group, cx));
                continue;
            }
            if let Some(id) = original.parameter() {
                if scope.is_some_and(|sync| !crate::visualizer::oscilloscope::active(sync, id)) {
                    continue;
                }
                if (!this.plots.is_empty()
                    && !crate::plugin::plot::effects::time::active_parameter(details, id))
                    || (synth && !synth::active(details, id))
                {
                    continue;
                }
                if synth && synth::advanced(id) {
                    extras.push(original);
                    continue;
                }
            }
            let adjusted;
            let control = if synth {
                adjusted = synth::control(original);
                adjusted.as_ref()
            } else {
                original
            };
            if selectors[group_index]
                && selector.is_none()
                && matches!(control, Control::Choice { .. })
            {
                if let Some(p) = super::rows::binding(details, control) {
                    selector = Some(
                        div().flex_1().min_w_0().flex().justify_end().child(
                            div()
                                .w_full()
                                .max_w(px(216.))
                                .child(crate::plugin::controls::input::view(control, p, this, cx)),
                        ),
                    );
                    continue;
                }
            }
            if pair_choices && matches!(control, Control::Choice { .. }) {
                flush_row(&mut rows, &mut cells);
                if let Some(p) = super::rows::binding(details, control) {
                    choices.push(crate::plugin::controls::input::view(control, p, this, cx));
                    if choices.len() == 2 {
                        flush_row(&mut rows, &mut choices);
                    }
                }
                continue;
            }
            flush_row(&mut rows, &mut choices);
            if matches!(control, Control::Oscillator { .. }) {
                if let Some(picker) =
                    crate::plugin::controls::oscillator_picker::view(this, group, cx)
                {
                    flush_row(&mut rows, &mut cells);
                    rows.push(picker);
                    continue;
                }
            }
            append(control, this, cols, &mut rows, &mut cells, cx);
            if synth {
                rows.extend(crate::plugin::controls::position_strip::view(
                    control, group, this, cx,
                ));
            }
        }
        flush_row(&mut rows, &mut choices);
        let inline = (this.small_panel() && oscillator
            || synth && this.page == "curves" && group_width >= 382.)
            && cells.len() == 2;
        if inline && !extras.is_empty() {
            cells.push(super::disclosure::control(this, &group.id, true, cx));
        }
        flush_row(&mut rows, &mut cells);
        if !extras.is_empty() {
            if env_heading && selector.is_none() {
                selector = Some(
                    div().flex_1().min_w_0().flex().justify_end().child(
                        div()
                            .w(px(142.))
                            .h_full()
                            .child(super::disclosure::control(this, &group.id, true, cx)),
                    ),
                );
            } else if !inline {
                rows.push(super::disclosure::control(this, &group.id, false, cx));
            }
            if this.expanded_groups.contains(&group.id) {
                for control in extras {
                    append(control, this, cols, &mut rows, &mut cells, cx);
                }
                flush_row(&mut rows, &mut cells);
            }
        }
        let band = (bands && group_index < 4).then_some(group_index + 1);
        modules = modules.child(
            div()
                .border_color(rgb(t.border))
                .flex_none()
                .flex_basis(relative(span))
                .min_w_0()
                .border_t_1()
                .when(column > 0, |d| d.border_l_1())
                .when(omit_title, |d| d.pt_2())
                .when(!omit_title, |d| {
                    d.child(super::selector::heading(
                        &group.title,
                        title_height,
                        width >= 720.,
                        band,
                        selector,
                        t,
                    ))
                })
                .child(
                    div()
                        .px_2()
                        .pb(px(if tight { 6. } else { 8. }))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .when(remaining && groups.len() > 1 && selected.is_none(), |d| {
                            d.w_full().max_w(px(640.)).mx_auto()
                        })
                        .children(rows),
                ),
        );
        column = (column + 1) % columns;
    }
    modules
}
