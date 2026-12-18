//! Direct access to long first pages when an editor has limited width or height.
use super::window::{DetailTab, PluginWindow};
use crate::{
    plugin::{
        appearance::Device,
        layout::model::{Layout, Page},
    },
    ui::tokens::font,
};
use gpui::{prelude::*, *};

// The card title is authoritative. Shorten only labels that cannot share a row.
pub(crate) fn caption(title: &str) -> &str {
    match title {
        "Oscillator A" => "Osc A",
        "Oscillator B" => "Osc B",
        "Oscillator C" => "Osc C",
        "Kit Master" => "Kit",
        "Noise Source" => "Source",
        "Harmonic Bank" => "Bank",
        "Formant & Timbre" => "Timbre",
        "Timing & output" => "Time & out",
        "Crossovers" => "Splits",
        "Low band" => "Low",
        "Mid band" => "Mid",
        "High band" => "High",
        "Cuts & output" => "Cuts & out",
        "Machine & saturation" => "Machine",
        "Head bump & tone" => "Tone",
        "Motion & output" => "Motion & out",
        "Routing & polarity" => "Routing",
        "Modulation & duck" => "Mod & duck",
        "Stereoize & output" => "Stereo & out",
        "Feedback & stereo" => "Feedback",
        "Crossovers & color" => "Splits & color",
        "Timing & detector" => "Detector",
        _ => title,
    }
}

fn first_with_groups<'a>(layout: &'a Layout, page_id: &str) -> Option<&'a Page> {
    layout
        .pages
        .first()
        .filter(|p| p.id == page_id && p.groups.len() >= 2)
}

fn section_index(page: &Page, parameter: &str) -> Option<usize> {
    page.groups.iter().position(|group| {
        group
            .controls
            .iter()
            .any(|control| control.bindings().contains(&parameter))
    })
}

impl PluginWindow {
    pub(crate) fn sections(&self) -> Option<&Page> {
        if self.tab != DetailTab::Panel || self.device == Device::External {
            return None;
        }
        let layout = self.panel.as_ref()?;
        if !super::fit::pinned(&layout.plugin_id, self.width, self.height) {
            return None;
        }
        first_with_groups(layout, &self.page)
    }

    pub(super) fn visible_section(&self) -> Option<usize> {
        Some(self.section.min(self.sections()?.groups.len() - 1))
    }

    /// The graph stays in place while dragging. Only the knobs below it change.
    pub(crate) fn reveal_parameter(&mut self, parameter: &str) {
        let Some(page) = self.sections() else {
            return;
        };
        if let Some(index) = section_index(page, parameter) {
            self.section = index;
        }
    }

    pub(super) fn section_bar(&self, cx: &mut Context<Self>) -> Option<Div> {
        let page = self.sections()?;
        let selected = self.visible_section()?;
        let wave = self.device == Device::Wave;
        let bands = self.panel.as_ref().is_some_and(|layout| {
            matches!(
                layout.plugin_id.as_str(),
                "oxitone.eq" | "oxitone.dynamic-eq"
            )
        });
        let t = self.panel_theme();
        let mut row = div().flex().items_center().when(!wave, |d| d.w_full());
        for (index, group) in page.groups.iter().enumerate() {
            let mut colors = t;
            let active = selected == index;
            if bands && index < 4 {
                colors.accent = t.track(index + 1);
            } else if wave {
                colors = self.oscillator_theme(&page.groups[index].id);
            }
            let key = format!("section-{index}");
            let bounds = self.parameter_bounds.clone();
            row = row.child(
                colors
                    .tab(key.clone(), caption(&group.title).to_owned(), active)
                    .whitespace_nowrap()
                    .h(px(28.))
                    .px_1()
                    .text_size(px(font::SMALL))
                    .when(wave, |d| d.w(px(48.)))
                    .when(!wave, |d| d.flex_1().min_w_0())
                    .relative()
                    .child(
                        canvas(
                            move |area, _, _| {
                                bounds.borrow_mut().insert(key.clone(), area);
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0()
                        .size_full(),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.focus(window, cx);
                        this.section = index;
                        this.choice_open = None;
                        this.graph_selected = None;
                        this.scroll.set_offset(point(px(0.), px(0.)));
                        cx.notify();
                    })),
            );
        }
        Some(if wave {
            row
        } else {
            div()
                .flex()
                .w_full()
                .min_w_0()
                .flex_shrink_0()
                .bg(rgb(t.panel))
                .border_b_1()
                .border_color(rgb(t.border))
                .child(row)
        })
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/panel/sections.rs"]
mod tests;
