//! Direct access to multi-group pages when an editor has limited width or height.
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
        "Amplitude envelope" | "Amplitude Envelope" => "Amp",
        "Filter envelope" | "Filter Envelope" => "Filter",
        "Modulation envelope" => "Mod",
        "Spectral Envelope" => "Spectrum",
        "LFO Modulation" => "LFO",
        "LFO 1 destinations" => "Depths",
        "Oscillator mix" => "Mix",
        "Voice & output" | "Voice & Output" => "Output",
        "Sub & noise" => "Sub",
        "Cymbals & Perc" => "Cymbals",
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

fn pinned_page<'a>(layout: &'a Layout, id: &str, width: f32, height: f32) -> Option<&'a Page> {
    let plugin = layout.plugin_id.as_str();
    if let Some(first) = first_with_groups(layout, id) {
        // At two columns a third module wraps below the graph. On a short
        // display use the same group switcher as the single-column layout.
        // Wavetable's oscillator trio already fits from 940 pt.
        let wrapped_row = first.groups.len() == 3
            && plugin != "oxitone.wavetable"
            && width < super::fit::WIDE
            && height < layout.size.height as f32 + 96.;
        return (wrapped_row || super::fit::pinned(plugin, width, height)).then_some(first);
    }
    let pin = match (plugin, id) {
        ("oxitone.wavetable", "shaping" | "modulation") => {
            width < super::fit::WIDE || height < 640.
        }
        ("oxitone.wavetable", "curves") => width < super::fit::ROOMY || height < 585.,
        ("oxitone.additive" | "oxitone.noise" | "oxitone.drumkit", _) => {
            super::fit::pinned(plugin, width, height)
        }
        _ => false,
    };
    layout
        .pages
        .iter()
        .find(|p| pin && p.id == id && p.groups.len() > 1)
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
        if self.tab != DetailTab::Panel {
            return None;
        }
        let layout = self.panel.as_ref()?;
        if self.device == Device::External {
            return layout.pages.iter().find(|page| {
                page.id == self.page && super::authored::pin(page, self.width, self.height)
            });
        }
        pinned_page(layout, &self.page, self.width, self.height - self.keybed())
    }

    pub(crate) fn oscillator_page(&self) -> bool {
        self.device == Device::Wave && self.page == "sound"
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
        let wave = self.oscillator_page();
        let bands = self.device != Device::External
            && self.panel.as_ref().is_some_and(|layout| {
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
            let label = if self.device == Device::External {
                &group.title
            } else {
                caption(&group.title)
            };
            let key = format!("section-{index}");
            let bounds = self.parameter_bounds.clone();
            row = row.child(
                colors
                    .tab(key.clone(), label.to_owned(), active)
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
                .border_b_1()
                .border_color(rgb(t.border))
                .child(row)
        })
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/panel/sections.rs"]
mod tests;
