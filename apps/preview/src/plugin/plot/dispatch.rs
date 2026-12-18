//! Cached, source-derived diagrams. Never samples a plugin instance or opens an audio device.

use crate::{engine::model::ViewProject, plugin::details::PluginDetails};

#[derive(Clone, Debug)]
pub struct Trace {
    pub label: String,
    pub points: Vec<(f32, f32)>,
    pub color: usize,
}
#[derive(Clone, Debug)]
pub struct Region {
    pub label: String,
    pub rect: [f32; 4],
    pub color: usize,
}
/// Display intent for bounded, source-derived geometry. Live meter taps are separate.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Diagram {
    #[default]
    Response,
    Equalizer,
    Transfer {
        knee: f32,
    },
    GainStep,
    Stereo,
    Room {
        width: f32,
    },
    Echoes,
    Decay {
        start: f32,
    },
    Harmonics,
    Pads,
    KitTone,
    Sample {
        root: u8,
    },
    SliceGrid,
}

#[derive(Clone, Debug)]
pub struct Plot {
    pub diagram: Diagram,
    pub frequency_limit: Option<f32>,
    pub title: String,
    pub detail: String,
    pub x: Vec<(f32, String)>,
    pub y: Vec<(f32, String)>,
    pub traces: Vec<Trace>,
    pub regions: Vec<Region>,
    pub keyboard: Option<Box<crate::plugin::sample_map::Keyboard>>,
    pub waveform: Option<std::sync::Arc<crate::playlist::sample_waveform::SampleWaveform>>,
    pub handles: Vec<crate::plugin::plot::graph::handle::Handle>,
    pub baseline: f32,
}
impl Plot {
    pub fn new(title: &str, detail: impl Into<String>) -> Self {
        Self {
            diagram: Diagram::default(),
            frequency_limit: None,
            title: title.into(),
            detail: detail.into(),
            x: vec![],
            y: vec![],
            traces: vec![],
            regions: vec![],
            keyboard: None,
            waveform: None,
            handles: vec![],
            baseline: 1.,
        }
    }
    pub fn curve(&mut self, label: &str, color: usize, f: impl Fn(f64) -> f64) {
        self.traces.push(Trace {
            label: label.into(),
            color,
            points: (0..=256)
                .map(|i| {
                    let x = i as f64 / 256.;
                    (x as f32, f(x).clamp(0., 1.) as f32)
                })
                .collect(),
        });
    }
}
pub struct Input<'a> {
    pub details: &'a PluginDetails,
    pub sample_rate: f64,
}
impl Input<'_> {
    pub fn id(&self) -> &str {
        &self.details.info.descriptor.plugin_id
    }
    pub fn v(&self, id: &str) -> f64 {
        self.details
            .parameters
            .iter()
            .find(|p| !p.host && p.spec.id == id)
            .map_or(0., |p| p.value)
    }
    pub fn hz_max(&self) -> f64 {
        20_000_f64.min(self.sample_rate * 0.49)
    }
    pub fn hz(&self, x: f64) -> f64 {
        20. * (self.hz_max() / 20.).powf(x)
    }
    pub fn frequency_axis(&self, plot: &mut Plot) {
        plot.frequency_limit = Some(self.hz_max() as f32);
        plot.x = [20., 100., 1000., 10_000., self.hz_max()]
            .into_iter()
            .filter(|hz| *hz <= self.hz_max())
            .map(|hz| {
                (
                    ((hz / 20.).ln() / (self.hz_max() / 20.).ln()) as f32,
                    if hz >= 1000. {
                        format!("{:.0}k", hz / 1000.)
                    } else {
                        format!("{hz:.0}")
                    },
                )
            })
            .collect();
    }
}

pub fn build(details: &PluginDetails, project: &ViewProject) -> Vec<Plot> {
    projected(details, project, None)
}

/// While dragging a sampler envelope use the accepted time scale, as for synth ADSRs.
pub fn projected(
    details: &PluginDetails,
    project: &ViewProject,
    axis: Option<super::envelope::geometry::TimeAxis>,
) -> Vec<Plot> {
    if details.info.library.is_some() || details.info.descriptor.plugin_version != "1.0.0" {
        return vec![];
    }
    let input = Input {
        details,
        sample_rate: project.snapshot.sample_rate as f64,
    };
    match input.id() {
        "oxitone.eq"
        | "oxitone.filter"
        | "oxitone.nonlinear-filter"
        | "oxitone.convolver"
        | "oxitone.de-esser"
        | "oxitone.resonator" => crate::plugin::plot::effects::filter::build(&input),
        "oxitone.compressor"
        | "oxitone.gate"
        | "oxitone.limiter"
        | "oxitone.maximizer"
        | "oxitone.transient-shaper"
        | "oxitone.compactor"
        | "oxitone.multiband"
        | "oxitone.multiband-dynamics" => crate::plugin::plot::effects::dynamics::build(&input),
        "oxitone.delay" | "oxitone.reverb" | "oxitone.chorus" | "oxitone.flanger"
        | "oxitone.phaser" | "oxitone.auto-pan" => {
            crate::plugin::plot::effects::time::build(&input)
        }
        "oxitone.clipper"
        | "oxitone.saturator"
        | "oxitone.distortion"
        | "oxitone.bitcrush"
        | "oxitone.pitch-shifter"
        | "oxitone.frequency-shifter" => crate::plugin::plot::effects::color::build(&input),
        "oxitone.stereo-imager" | "oxitone.dynamic-eq" | "oxitone.spectral-balancer" => {
            super::effects::mastering::build(&input)
        }
        "oxitone.multiband-transient" | "oxitone.bus-compressor" => {
            super::effects::mastering_dynamics::build(&input)
        }
        "oxitone.bass-enhancer" | "oxitone.bass-contour" | "oxitone.isolator" => {
            super::effects::lowend::build(&input)
        }
        "oxitone.warmth" | "oxitone.exciter" | "oxitone.tape" => {
            super::effects::tone::build(&input)
        }
        "oxitone.spreader" | "oxitone.utility" | "oxitone.balance" => {
            super::effects::stereo::build(&input)
        }
        "oxitone.sampler" | "oxitone.multisampler" | "oxitone.slicer" => {
            crate::plugin::plot::instruments::sample::build(&input, project, axis)
        }
        "oxitone.drumkit" => super::instruments::drumkit::build(&input),
        "oxitone.additive" => super::instruments::additive::build(&input),
        "oxitone.noise" => super::instruments::noise::build(&input),
        _ => vec![],
    }
}
