//! A device keeps the same pictogram in the playlist, mixer, library and editor.
//! Only known, built-in 1.0 devices receive a family color or dedicated controls.
use crate::{app::preview::Preview, ui::theme::Theme};
use gpui::{prelude::*, *};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Wave,
    Partials,
    Noise,
    Pads,
    Sample,
    Tone,
    Dynamics,
    Drive,
    Tape,
    Delay,
    Space,
    Motion,
    Stereo,
    Monitor,
    Utility,
    External,
}

impl Device {
    pub fn for_plugin(id: &str, version: &str, builtin: bool) -> Self {
        if !builtin || version != "1.0.0" {
            return Self::External;
        }
        match id.strip_prefix("oxitone.") {
            Some("wavetable") => Self::Wave,
            Some("additive") => Self::Partials,
            Some("noise") => Self::Noise,
            Some("drumkit") => Self::Pads,
            Some("sampler" | "multisampler" | "slicer") => Self::Sample,
            Some(
                "filter" | "nonlinear-filter" | "eq" | "dynamic-eq" | "isolator" | "bass-contour"
                | "spectral-balancer",
            ) => Self::Tone,
            Some(
                "compressor"
                | "bus-compressor"
                | "gate"
                | "limiter"
                | "compactor"
                | "multiband"
                | "multiband-dynamics"
                | "multiband-transient"
                | "de-esser"
                | "maximizer"
                | "transient-shaper",
            ) => Self::Dynamics,
            Some(
                "distortion" | "clipper" | "saturator" | "bitcrush" | "exciter" | "warmth"
                | "bass-enhancer",
            ) => Self::Drive,
            Some("tape") => Self::Tape,
            Some("delay") => Self::Delay,
            Some("reverb" | "convolver" | "resonator") => Self::Space,
            Some(
                "chorus" | "phaser" | "flanger" | "pitch-shifter" | "frequency-shifter"
                | "auto-pan",
            ) => Self::Motion,
            Some("balance" | "spreader" | "stereo-imager") => Self::Stereo,
            _ if crate::visualizer::is_visualizer(id) => Self::Monitor,
            Some("utility") => Self::Utility,
            _ => Self::External,
        }
    }

    pub fn channel(this: &Preview, id: &str) -> Self {
        let Some(project) = &this.project else {
            return Self::External;
        };
        let Some(channel) = project.snapshot.channels.iter().find(|c| c.id == id) else {
            return Self::External;
        };
        let instrument = &channel.instrument;
        let key = (
            instrument.plugin_id.clone(),
            instrument.plugin_version.clone(),
        );
        let bundled = project
            .plugins
            .get(&key)
            .is_some_and(|info| info.library.is_none());
        Self::for_plugin(&key.0, &key.1, bundled)
    }

    pub fn palette_index(self) -> usize {
        match self {
            Self::Wave | Self::Utility | Self::External => 0,
            Self::Tape | Self::Partials => 1,
            Self::Motion | Self::Space => 2,
            Self::Sample | Self::Monitor | Self::Stereo => 3,
            Self::Pads | Self::Dynamics => 4,
            Self::Tone => 5,
            Self::Drive => 6,
            Self::Delay | Self::Noise => 7,
        }
    }

    pub fn tint(self, theme: Theme) -> u32 {
        let index = self.palette_index();
        if theme.dark {
            theme.track(index)
        } else {
            crate::ui::theme::mix(theme.track(index), theme.text, 0.23)
        }
    }

    pub fn glyph(self, color: u32, diameter: f32) -> impl IntoElement {
        canvas(
            |_, _, _| {},
            move |at, _, window, _| {
                let at = |x: f32, y: f32| {
                    at.origin + point(px(x * diameter / 20.), px(y * diameter / 20.))
                };
                let mut path = PathBuilder::stroke(px((diameter * 0.072).max(1.1)));
                let mut line = |vertices: &[(f32, f32)]| {
                    for (i, &(x, y)) in vertices.iter().enumerate() {
                        if i == 0 {
                            path.move_to(at(x, y));
                        } else {
                            path.line_to(at(x, y));
                        }
                    }
                };
                match self {
                    Self::Wave | Self::Motion | Self::Tone => {
                        for j in 0..if self == Self::Tone { 1 } else { 2 } {
                            let points: [_; 21] = std::array::from_fn(|i| {
                                let x = i as f32 / 20.;
                                let y = match self {
                                    Self::Tone => {
                                        13. - 10. * (-((x - 0.37) * 6.).powi(2)).exp()
                                            + 3. * (-((x - 0.75) * 7.).powi(2)).exp()
                                    }
                                    Self::Wave => {
                                        8. + 4. * j as f32 - 4.4 * (x * std::f32::consts::TAU).sin()
                                    }
                                    _ => {
                                        10. - 5.5
                                            * (x * std::f32::consts::TAU + j as f32 * 1.75).sin()
                                    }
                                };
                                (1. + x * 18., y)
                            });
                            line(&points);
                        }
                    }
                    Self::Partials | Self::Noise | Self::Delay | Self::Sample | Self::Monitor => {
                        let bars = match self {
                            Self::Delay => [16., 0., 12., 0., 8., 0., 4.],
                            Self::Noise => [6., 12., 5., 17., 8., 14., 4.],
                            Self::Partials => [16., 7., 13., 5., 9., 4., 3.],
                            Self::Monitor => [6., 12., 15., 8., 13., 6., 4.],
                            _ => [4., 10., 16., 8., 12., 6., 3.],
                        };
                        for (i, h) in bars.into_iter().enumerate() {
                            if h == 0. {
                                continue;
                            }
                            let x = 2. + i as f32 * 2.6;
                            let end = if matches!(self, Self::Partials | Self::Monitor) {
                                18.
                            } else {
                                10. + h / 2.
                            };
                            line(&[(x, end - h), (x, end)]);
                        }
                    }
                    Self::Space => {
                        for i in 0..3 {
                            let p = i as f32 * 2.7 + 1.8;
                            line(&[(p, 19. - p), (p, p), (20. - p, p), (20. - p, 19. - p)]);
                        }
                    }
                    Self::Pads | Self::External => {
                        for (x, y) in [(2., 2.), (11., 2.), (2., 11.), (11., 11.)] {
                            line(&[(x, y), (x + 7., y), (x + 7., y + 7.), (x, y + 7.), (x, y)]);
                        }
                    }
                    Self::Dynamics => {
                        line(&[(2., 18.), (11., 7.), (18., 5.)]);
                        line(&[(2., 5.), (8., 5.)]);
                        line(&[(5., 2.), (5., 8.)]);
                    }
                    Self::Drive => line(&[
                        (1., 11.),
                        (4., 4.),
                        (8., 4.),
                        (12., 16.),
                        (16., 16.),
                        (19., 9.),
                    ]),
                    Self::Stereo | Self::Tape => {
                        for cx in [6., 14.] {
                            let points: [_; 25] = std::array::from_fn(|i| {
                                let a = i as f32 * std::f32::consts::TAU / 24.;
                                (
                                    cx + 4.5 * a.cos(),
                                    if self == Self::Tape {
                                        8. + 4.5 * a.sin()
                                    } else {
                                        10. + 7. * a.sin()
                                    },
                                )
                            });
                            line(&points);
                        }
                        if self == Self::Tape {
                            line(&[(2., 16.), (18., 16.)]);
                        }
                    }
                    Self::Utility => {
                        for (x, y) in [(4., 7.), (10., 13.), (16., 5.)] {
                            line(&[(x, 2.), (x, 18.)]);
                            line(&[(x - 2., y), (x + 2., y)]);
                        }
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(color));
                }
            },
        )
        .size(px(diameter))
        .flex_shrink_0()
    }
}
