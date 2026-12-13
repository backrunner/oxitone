//! Real-time DAW visualizer panel routing, layouts, parameter lookup, and choice labels.
pub mod fft;
pub mod loudness;
mod loudness_view;
pub mod oscilloscope;
mod oscilloscope_view;
pub mod spectrogram;
mod spectrogram_view;
pub mod spectrum;
mod spectrum_view;
pub mod store;
#[cfg(test)]
#[path = "../../tests/unit/visualizer/tests.rs"]
mod tests;
pub mod vectorscope;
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
        ("oxitone.vectorscope", "mode") => &["Polar M/S", "Lissajous L/R"],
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
            ("Analysis", &["resolution", "channelMode", "smoothing"]),
            (
                "Scale & Display",
                &["tiltDb", "floorDb", "peakHold", "freeze"],
            ),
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
                &["floorDb", "tiltDb", "palette", "freeze"],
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

pub fn panel_view(this: &PluginWindow, _width: f32, cx: &mut Context<PluginWindow>) -> Div {
    let t = this.theme;
    let Some(details) = &this.details else {
        return div();
    };
    let params = Params::Details(details);
    let frozen = params.b("freeze", false);
    let bypassed = details
        .parameters
        .iter()
        .find(|p| p.host && p.spec.id == "bypass")
        .is_some_and(|p| p.value >= 0.5);

    let (playing, sample_rate, bpm) =
        this.owner
            .upgrade()
            .map_or((false, 48_000.0, 120.0), |owner| {
                let preview = owner.read(cx);
                let sr = preview
                    .project
                    .as_ref()
                    .map_or(48_000.0, |p| f64::from(p.snapshot.sample_rate));
                let bpm = preview.project.as_ref().map_or(120.0, |p| {
                    p.plan.tempo.bpm_at_frame(preview.playback.audible)
                });
                (preview.playback.playing, sr, bpm)
            });

    let status = if bypassed {
        ("Bypassed", t.muted)
    } else if frozen {
        ("Frozen", t.gold)
    } else if playing {
        ("Live", t.accent)
    } else {
        ("Paused", t.muted)
    };

    let owner_entity = this.owner.upgrade();
    enum Ready {
        Div(Div),
        Spectrum(spectrum_view::Prepared),
        Spectrogram(spectrogram_view::Prepared),
    }
    let ready = {
        let preview_ref = owner_entity.as_ref().map(|o| o.read(cx));
        let state = preview_ref.and_then(|p| p.visualizers.states.get(&this.identity));
        match details.info.descriptor.plugin_id.as_str() {
            "oxitone.spectrum" => {
                let s = match state {
                    Some(AnalyzerState::Spectrum(s)) => Some(s),
                    _ => None,
                };
                Ready::Spectrum(spectrum_view::prepare(
                    s,
                    &params,
                    sample_rate,
                    this.visualizer_hover,
                ))
            }
            "oxitone.oscilloscope" => {
                let s = match state {
                    Some(AnalyzerState::Oscilloscope(s)) => Some(s),
                    _ => None,
                };
                Ready::Div(oscilloscope_view::view(s, &params, sample_rate, bpm, this))
            }
            "oxitone.vectorscope" => {
                let s = match state {
                    Some(AnalyzerState::Vectorscope(s)) => Some(s),
                    _ => None,
                };
                Ready::Div(vectorscope_view::view(s, &params, this))
            }
            "oxitone.spectrogram" => {
                let s = match state {
                    Some(AnalyzerState::Spectrogram(s)) => Some(s),
                    _ => None,
                };
                Ready::Spectrogram(spectrogram_view::prepare(
                    s,
                    &params,
                    sample_rate,
                    this.visualizer_hover,
                ))
            }
            "oxitone.loudness" => {
                let s = match state {
                    Some(AnalyzerState::Loudness(s)) => Some(s.as_ref()),
                    _ => None,
                };
                Ready::Div(loudness_view::view(s, &params, this))
            }
            _ => Ready::Div(div()),
        }
    };
    let body = match ready {
        Ready::Div(d) => d,
        Ready::Spectrum(prepared) => spectrum_view::render(prepared, this, cx),
        Ready::Spectrogram(prepared) => spectrogram_view::render(prepared, this, cx),
    };

    let is_loudness = details.info.descriptor.plugin_id == "oxitone.loudness";
    div()
        .w_full()
        .p_2()
        .rounded_md()
        .bg(rgb(t.panel))
        .border_1()
        .border_color(rgb(t.border))
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().size(px(7.0)).rounded_full().bg(rgb(status.1)))
                        .child(
                            div()
                                .text_size(px(font::CAPTION))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(status.1))
                                .child(status.0),
                        )
                        .child(
                            div()
                                .text_size(px(font::CAPTION))
                                .text_color(rgb(t.muted))
                                .child("· Insert tap (passthrough)"),
                        ),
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
                }),
        )
        .child(body)
}
