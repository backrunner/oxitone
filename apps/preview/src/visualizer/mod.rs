//! Real-time DAW visualizer panel routing, layouts, parameter lookup, and choice labels.
pub mod fft;
mod frequency_axis;
mod goniometer;
pub mod loudness;
mod loudness_view;
pub mod oscilloscope;
mod oscilloscope_plot;
mod oscilloscope_view;
mod plot_area;
mod reference;
#[cfg(test)]
#[path = "../../tests/unit/visualizer/signal_modes.rs"]
mod signal_modes;
pub mod spectrogram;
mod spectrogram_view;
pub mod spectrum;
mod spectrum_view;
pub mod store;
#[cfg(test)]
#[path = "../../tests/unit/visualizer/tests.rs"]
mod tests;
pub mod vectorscope;
mod vectorscope_trace;
mod vectorscope_view;

pub use store::{AnalyzerState, VisualizerStore};

use crate::plugin::details::PluginDetails;
use crate::plugin::layout::model::{Group, Page};
use crate::plugin::panel::window::PluginWindow;
use crate::ui::tokens::font;
use gpui::{prelude::*, *};
use oxitone_core::wire::EffectRef;
use oxitone_graph::PluginDescriptor;
use std::collections::BTreeMap;

pub fn is_visualizer(plugin_id: &str) -> bool {
    oxitone_mixer::is_visualizer_plugin(plugin_id)
}

pub fn choice_labels(plugin_id: &str, id: &str) -> &'static [&'static str] {
    match (plugin_id, id) {
        ("oxitone.spectrum", "resolution") => &["1024", "2048", "4096"],
        ("oxitone.spectrum", "channelMode") => &["Stereo", "Left / Right", "Mid / Side"],
        ("oxitone.oscilloscope", "syncMode") => &["Trigger", "Free", "Beat"],
        ("oxitone.oscilloscope", "channelMode") => &["Overlay L/R", "Split L/R", "Mid / Side"],
        ("oxitone.vectorscope", "mode") => &["Lissajous M/S", "XY L/R"],
        ("oxitone.spectrogram", "resolution") => &["512", "1024", "2048"],
        ("oxitone.spectrogram", "speed") => &["Slow", "Medium", "Fast"],
        ("oxitone.spectrogram", "channelMode") => &["Stereo", "Mid", "Side"],
        ("oxitone.spectrogram", "palette") => &["Magma", "Cyan", "Mono"],
        _ => &[],
    }
}

pub fn pages(descriptor: &PluginDescriptor) -> Option<Vec<Page>> {
    if descriptor.plugin_version != "1.0.0" {
        return None;
    }
    let groups: &[(&str, &[&str])] = match descriptor.plugin_id.as_str() {
        "oxitone.spectrum" => &[
            ("Analysis", &["resolution", "smoothing", "peakHold"]),
            ("Display", &["channelMode", "tiltDb", "floorDb", "freeze"]),
        ],
        "oxitone.oscilloscope" => &[
            ("Timebase", &["syncMode", "windowMs", "windowBeats"]),
            (
                "Display & Trigger",
                &["channelMode", "gainDb", "triggerLevel", "freeze"],
            ),
        ],
        "oxitone.vectorscope" => &[("Stereo Field", &["mode", "gainDb", "persistence", "freeze"])],
        "oxitone.spectrogram" => &[
            ("Analysis", &["resolution", "speed", "channelMode"]),
            (
                "Scale & Palette",
                &["palette", "floorDb", "tiltDb", "freeze"],
            ),
        ],
        "oxitone.loudness" => &[(
            "Metering",
            &["targetLufs", "historySeconds", "rangeDb", "freeze"],
        )],
        _ => return None,
    };
    Some(vec![Page {
        id: "main".into(),
        title: "Visualizer".into(),
        groups: groups
            .iter()
            .enumerate()
            .map(|(index, (title, ids))| {
                let controls: Vec<_> = ids
                    .iter()
                    .map(|id| crate::plugin::controls::builtin::control(descriptor, id))
                    .collect();
                Group {
                    id: format!("group-{index}"),
                    title: (*title).into(),
                    columns: controls
                        .iter()
                        .filter(|c| {
                            !matches!(c, crate::plugin::layout::model::Control::Choice { .. })
                        })
                        .count()
                        .clamp(1, 4) as u32,
                    controls,
                }
            })
            .collect(),
    }])
}

pub enum Params<'a> {
    Details(&'a PluginDetails),
    Map(Option<&'a BTreeMap<String, f64>>),
}

impl<'a> Params<'a> {
    pub fn from_effect(effect: Option<&'a EffectRef>) -> Self {
        Self::Map(effect.map(|e| &e.parameters))
    }

    pub fn v(&self, id: &str, default: f64) -> f64 {
        match self {
            Self::Details(details) => details
                .parameters
                .iter()
                .find(|p| !p.host && p.spec.id == id)
                .map_or(default, |p| p.value),
            Self::Map(Some(map)) => map.get(id).copied().unwrap_or(default),
            Self::Map(None) => default,
        }
    }

    pub fn i(&self, id: &str, default: i32) -> i32 {
        self.v(id, f64::from(default)).round() as i32
    }

    pub fn b(&self, id: &str, default: bool) -> bool {
        self.v(id, if default { 1.0 } else { 0.0 }) >= 0.5
    }
}

pub fn panel_view(this: &PluginWindow, cx: &mut Context<PluginWindow>) -> Div {
    let t = this.screen_theme();
    let Some(details) = &this.details else {
        return div();
    };
    let params = Params::Details(details);
    let (sample_rate, bpm) = this.owner.upgrade().map_or((48_000.0, 120.0), |owner| {
        let preview = owner.read(cx);
        let sr = preview
            .project
            .as_ref()
            .map_or(48_000.0, |p| f64::from(p.snapshot.sample_rate));
        let bpm = preview.project.as_ref().map_or(120.0, |p| {
            p.plan.tempo.bpm_at_frame(preview.playback.audible)
        });
        (sr, bpm)
    });

    let owner_entity = this.owner.upgrade();
    let body = {
        let preview_ref = owner_entity.as_ref().map(|o| o.read(cx));
        let state = preview_ref.and_then(|p| p.visualizers.states.get(&this.identity));
        match details.info.descriptor.plugin_id.as_str() {
            "oxitone.spectrum" => {
                let s = match state {
                    Some(AnalyzerState::Spectrum(s)) => Some(s),
                    _ => None,
                };
                spectrum_view::view(s, &params, sample_rate, this, cx)
            }
            "oxitone.oscilloscope" => {
                let s = match state {
                    Some(AnalyzerState::Oscilloscope(s)) => Some(s),
                    _ => None,
                };
                oscilloscope_view::view(s, &params, sample_rate, bpm, this, cx)
            }
            "oxitone.vectorscope" => {
                let s = match state {
                    Some(AnalyzerState::Vectorscope(s)) => Some(s),
                    _ => None,
                };
                vectorscope_view::view(s, &params, this)
            }
            "oxitone.spectrogram" => {
                let s = match state {
                    Some(AnalyzerState::Spectrogram(s)) => Some(s),
                    _ => None,
                };
                spectrogram_view::view(s, &params, sample_rate, this, cx)
            }
            "oxitone.loudness" => {
                let s = match state {
                    Some(AnalyzerState::Loudness(s)) => Some(s.as_ref()),
                    _ => None,
                };
                loudness_view::view(s, &params, this, cx)
            }
            _ => div(),
        }
    };

    let display = match this.identity() {
        Some(identity) => crate::plugin::skin::screen::screen(identity, t.scope, this.theme.dark),
        None => div().bg(rgb(t.scope)),
    };
    let gap = if this.width < 720. { 3. } else { 5. };
    div()
        .w_full()
        .flex()
        .flex_col()
        .flex_grow(1.)
        .p(px(gap))
        .child(
            display
                .w_full()
                .flex_grow(1.)
                .flex()
                .flex_col()
                .text_color(rgb(t.text))
                .child(body),
        )
}

/// Show the actual analyzer state next to its power switch. The host bypass
/// name already occupies this space while bypass is engaged.
pub(crate) fn status(this: &PluginWindow, cx: &mut Context<PluginWindow>) -> Div {
    let Some(details) = &this.details else {
        return div();
    };
    let t = this.panel_theme();
    let bypassed = details
        .parameters
        .iter()
        .any(|p| p.host && p.spec.id == "bypass" && p.value >= 0.5);
    let frozen = Params::Details(details).b("freeze", false);
    let live = this
        .owner
        .upgrade()
        .is_some_and(|p| p.read(cx).playback.playing);
    let (label, color) = if frozen {
        ("Frozen", t.gold)
    } else if live {
        ("Live", t.accent)
    } else {
        ("Paused", t.muted)
    };
    let is_loudness = details.info.descriptor.plugin_id == "oxitone.loudness";
    div()
        .flex()
        .items_center()
        .gap_3()
        .when(!bypassed, |d| {
            d.child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(font::SMALL))
                    .text_color(rgb(color))
                    .child(label),
            )
        })
        .child(t.separator())
        .child(
            div()
                .text_size(px(font::CAPTION))
                .text_color(rgb(t.muted))
                .child(if this.width < 500. {
                    "Insert tap"
                } else {
                    "Insert tap · 0 latency"
                }),
        )
        .when(is_loudness, |d| {
            d.child(
                t.ghost("visualizer-loudness-reset", "Reset")
                    .on_click(cx.listener(|this, _, window, cx| {
                        let identity = this.identity.clone();
                        let _ = this.owner.update(cx, |owner, cx| {
                            owner.visualizers.reset_loudness(&identity);
                            cx.notify();
                        });
                        this.focus(window, cx);
                        cx.notify();
                    })),
            )
        })
}
