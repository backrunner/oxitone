//! Align built-in modules on one console. Authored layouts retain their own groups and order.
use super::rows::{append, flush_row};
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
    let t = this.panel_theme();
    let details = this.details.as_ref().unwrap();
    let key = (
        details.info.descriptor.plugin_id.clone(),
        details.info.descriptor.plugin_version.clone(),
    );
    let builtin = !this.project.panels.layouts.contains_key(&key)
        && this.device != crate::plugin::appearance::Device::External;
    let synth = builtin && synth::bundled(details);
    let id = details.info.descriptor.plugin_id.as_str();
    let scope = (builtin && id == "oxitone.oscilloscope")
        .then(|| crate::visualizer::Params::Details(details).i("syncMode", 0));
    let bands = builtin && matches!(id, "oxitone.eq" | "oxitone.dynamic-eq");
    let selected = this.visible_section();
    let four_across = builtin
        && width >= super::fit::WIDE
        && (bands
            || id == "oxitone.multiband-transient"
            || (id == "oxitone.drumkit" && groups[0].id == "master"));
    let trio = builtin
        && groups.len() == 3
        && if synth {
            groups[0].id == "oscA" && this.oscillators().three_across
        } else {
            width >= super::fit::WIDE
        };
    let columns = if selected.is_some() {
        1
    } else if four_across {
        4
    } else if trio {
        3
    } else if builtin && width >= 720. && groups.len() > 1 {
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
    let tight = builtin && this.tight_rows();
    let omit_title = selected.is_some() || (tight && width < 720. && groups.len() == 1);
    let can_tuck = builtin && !synth && !omit_title && width >= 720.;
    let selectors: Vec<_> = groups
        .iter()
        .map(|group| can_tuck && super::selector::fits(group, details, width * span(group), cx))
        .collect();
    let title_height = if selectors.contains(&true) {
        42.
    } else if tight {
        26.
    } else {
        32.
    };
    let mut modules = div()
        .w_full()
        .flex()
        .flex_wrap()
        .when(!builtin, |d| d.gap_2().items_start());
    let mut column = 0;
    for (group_index, group) in groups.iter().enumerate() {
        if selected.is_some_and(|i| i != group_index)
            || (synth && !synth::group_visible(details, &group.id))
        {
            continue;
        }
        let remaining = !synth && group_index == groups.len() - 1 && column == 0;
        let span = if remaining { 1. } else { span(group) };
        let group_width = if builtin { width * span } else { width - 40. };
        let cols = if selected.is_some() && !synth {
            let dials = group
                .controls
                .iter()
                .filter(|c| matches!(c, Control::Knob { .. } | Control::Toggle { .. }))
                .count() as u32;
            super::fit::columns(group_width - 18., dials, width < 720.)
        } else {
            group.columns.min(
                ((group_width - 18.)
                    / if four_across {
                        72.
                    } else if trio {
                        76.
                    } else {
                        82.
                    })
                .floor()
                .max(1.) as u32,
            )
        };
        let oscillator = synth && group.id.starts_with("osc");
        let pair_choices = oscillator || (this.small_panel() && !synth);

        let mut rows = Vec::new();
        if synth && matches!(group.id.as_str(), "lfo3" | "lfo4") {
            rows.push(crate::plugin::plot::response_view::drawn_lfo(
                &group.id,
                details,
                this.screen_theme(),
            ));
        }
        let mut cells = Vec::new();
        let mut extras = Vec::new();
        let mut choices = Vec::new();
        let mut selector = None;
        // Keep selector rows below the encoders so each bank shares the same baseline.
        let at_foot = |c: &&Control| builtin && !synth && matches!(c, Control::Choice { .. });
        let controls = group.controls.iter();
        for original in controls
            .clone()
            .filter(|c| !at_foot(c))
            .chain(controls.filter(at_foot))
        {
            if !original.visual() {
                let id = original.bindings()[0];
                if scope.is_some_and(|sync| !crate::visualizer::oscilloscope::active(sync, id)) {
                    continue;
                }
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
            if selectors[group_index] && matches!(control, Control::Choice { .. }) {
                if let Some(p) = details
                    .parameters
                    .iter()
                    .find(|p| !p.host && p.spec.id == control.bindings()[0])
                {
                    selector = Some(
                        div().flex_1().min_w_0().flex().justify_end().child(
                            div()
                                .w_full()
                                .max_w(px(216.))
                                .child(crate::plugin::controls::input::view(&control, p, this, cx)),
                        ),
                    );
                    continue;
                }
            }
            if pair_choices && matches!(control, Control::Choice { .. }) {
                flush_row(&mut rows, &mut cells);
                if let Some(p) = details
                    .parameters
                    .iter()
                    .find(|p| !p.host && p.spec.id == control.bindings()[0])
                {
                    choices.push(crate::plugin::controls::input::view(&control, p, this, cx));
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
            append(&control, this, cols, &mut rows, &mut cells, cx);
            if synth {
                rows.extend(crate::plugin::controls::position_strip::view(
                    &control, group, this, cx,
                ));
            }
        }
        flush_row(&mut rows, &mut choices);
        let inline = this.small_panel() && oscillator && cells.len() == 2;
        if inline && !extras.is_empty() {
            cells.push(super::disclosure::control(this, &group.id, true, cx));
        }
        flush_row(&mut rows, &mut cells);
        if !extras.is_empty() {
            if !inline {
                rows.push(super::disclosure::control(this, &group.id, false, cx));
            }
            if this.expanded_groups.contains(&group.id) {
                for control in extras {
                    append(control, this, cols, &mut rows, &mut cells, cx);
                }
                flush_row(&mut rows, &mut cells);
            }
        }
        let show_band = bands && group_index < 4;
        modules = modules.child(
            div()
                .flex_1()
                .flex_basis(px((cols as f32 * 82. + 18.).max((width - 48.) * 0.5)))
                .min_w(px(cols as f32 * 82. + 18.))
                .when(!builtin, |d| d.bg(rgb(t.panel)))
                .border_color(rgb(t.border))
                .when(builtin, |d| {
                    d.flex_none()
                        .flex_basis(relative(span))
                        .min_w_0()
                        .border_t_1()
                        .when(column > 0, |d| d.border_l_1())
                })
                .when(!builtin, |d| d.rounded(px(radius::LG)).border_1())
                .when(omit_title, |d| d.pt_2())
                .when(!omit_title, |d| {
                    d.child(
                        div()
                            .h(px(title_height))
                            .px_3()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_size(px(font::SMALL))
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(show_band, |d| {
                                d.child(
                                    div()
                                        .text_color(rgb(t.track(group_index + 1)))
                                        .font(crate::ui::theme::numeric_font(FontWeight::BOLD))
                                        .child(format!("{:02}", group_index + 1)),
                                )
                            })
                            .child(group.title.clone())
                            .children(selector),
                    )
                })
                .child(
                    div()
                        .px_2()
                        .pb(px(if tight { 6. } else { 8. }))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(rows),
                ),
        );
        column = (column + 1) % columns;
    }
    modules
}
