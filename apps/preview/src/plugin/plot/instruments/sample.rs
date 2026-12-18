//! Instrument maps come from source regions/slices. No synthetic sample waveform is displayed.
use crate::plugin::{
    controls::parameter_drag::Range,
    details::PluginDetails,
    plot::envelope::geometry::TimeAxis,
    plot::graph::handle::{Axis, Handle},
    sample_map::Keyboard,
};
use crate::{
    engine::model::ViewProject,
    plugin::plot::dispatch::{Diagram, Input, Plot, Region, Trace},
};
const ADSR: [&str; 4] = ["amp.attack", "amp.decay", "amp.sustain", "amp.release"];

pub(crate) fn axis(d: &PluginDetails) -> Option<TimeAxis> {
    matches!(
        d.info.descriptor.plugin_id.as_str(),
        "oxitone.sampler" | "oxitone.multisampler"
    )
    .then(|| TimeAxis::new(ADSR.map(|id| crate::plugin::layout::synth::visibility::value(d, id))))
}

pub fn build(p: &Input<'_>, project: &ViewProject, axis: Option<TimeAxis>) -> Vec<Plot> {
    let usable = |id: &str| {
        project
            .sample_waveforms
            .get(id)
            .filter(|wave| !wave.peaks.is_empty() && wave.frames > 0 && wave.sample_rate > 0)
            .cloned()
    };
    if p.id() == "oxitone.slicer" {
        let mut plot = slices(p);
        if let Some(state) = p
            .details
            .state
            .as_ref()
            .filter(|s| s["slices"]["grid"].as_u64().is_some())
        {
            if let Some(wave) = state["sampleId"].as_str().and_then(usable) {
                plot.diagram = Diagram::SliceGrid;
                plot.waveform = Some(wave);
                plot.y = vec![
                    (0.26, "PCM".into()),
                    (0.6, "2×".into()),
                    (0.8, "1×".into()),
                    (1., "0".into()),
                ];
                for (i, r) in plot.regions.iter_mut().enumerate() {
                    r.rect[3] *= 0.4;
                    r.rect[1] = 1. - r.rect[3];
                    r.color = 0;
                    r.label = format!("{:02}", i + 1);
                }
            }
        }
        return vec![plot];
    }
    if p.id() == "oxitone.sampler" {
        if let Some(wave) = p
            .details
            .resources
            .iter()
            .find(|(k, _)| k == "sample")
            .and_then(|(_, id)| usable(id))
        {
            let end = wave.frames as f64 / wave.sample_rate as f64;
            let root = p.v("rootKey") as u8;
            let mut plot = Plot::new(
                "Waveform",
                format!("{} kHz", f64::from(wave.sample_rate) / 1000.),
            );
            plot.diagram = Diagram::Sample { root };
            plot.waveform = Some(wave);
            plot.x = (0..=4)
                .map(|i| (i as f32 / 4., format!("{:.3} s", end * i as f64 / 4.)))
                .collect();
            plot.y = vec![(0., "+1".into()), (0.5, "0".into()), (1., "−1".into())];
            plot.handles.push(Handle {
                label: "S".into(),
                color: 0,
                position: ((p.v("start") / end).min(1.) as f32, 0.08),
                x: Some(Axis::new("start", Range::linear(0., end))),
                y: None,
                auxiliary: None,
            });
            return vec![plot, envelope(p, axis)];
        }
    }
    let mut mapping = Plot::new("Keyboard map", "Key / velocity");
    mapping.x = [0, 36, 60, 84, 127]
        .map(|n| ((n as f32 + 0.5) / 128., crate::piano::layout::note_name(n)))
        .to_vec();
    mapping.y = vec![(0., "127".into()), (0.5, "64".into()), (1., "1".into())];
    if p.id() == "oxitone.multisampler" {
        if let Some(regions) = p
            .details
            .state
            .as_ref()
            .and_then(|s| s.get("regions"))
            .and_then(|s| s.as_array())
        {
            for (i, region) in regions.iter().enumerate() {
                let pair = |id: &str, index: usize| region[id][index].as_f64().unwrap_or(0.);
                let (lo, hi, soft, loud) = (
                    pair("keyRange", 0),
                    pair("keyRange", 1),
                    pair("velocityRange", 0),
                    pair("velocityRange", 1),
                );
                mapping.regions.push(Region {
                    label: format!("Zone {}", i + 1),
                    color: i % 6,
                    rect: [
                        (lo / 128.) as f32,
                        (1. - loud / 127.) as f32,
                        ((hi - lo + 1.) / 128.) as f32,
                        ((loud - soft + 1.) / 127.) as f32,
                    ],
                });
            }
        }
        mapping.keyboard = Some(Box::new(
            Keyboard::new(0, 127).bind(p.details, &mapping.regions),
        ));
    } else {
        mapping.keyboard = Some(Box::new(Keyboard::new(0, 127)));
        let root = p.v("rootKey") as u8;
        mapping.regions.push(Region {
            label: format!("Root {}", crate::piano::layout::note_name(root)),
            rect: [0., 0., 1., 1.],
            color: 0,
        });
        mapping.traces.push(Trace {
            label: String::new(),
            color: 1,
            points: vec![
                ((root as f32 + 0.5) / 128., 0.),
                ((root as f32 + 0.5) / 128., 1.),
            ],
        });
    }
    vec![mapping, envelope(p, axis)]
}
fn envelope(p: &Input<'_>, basis: Option<TimeAxis>) -> Plot {
    let values = ADSR.map(|id| p.v(id));
    let axis = basis.unwrap_or_else(|| TimeAxis::new(values));
    let points = axis.points(values);
    let mut plot = Plot::new("Amplitude", "ADSR · illustrative hold");
    plot.x = (0..=4)
        .map(|i| (i as f32 / 4., format!("{:.2} s", axis.end * i as f64 / 4.)))
        .collect();
    plot.y = vec![(0., "1".into()), (0.5, "0.5".into()), (1., "0".into())];
    plot.handles = axis.handles(ADSR, &points);
    plot.traces.push(Trace {
        label: String::new(),
        color: 0,
        points,
    });
    plot
}
fn slices(p: &Input<'_>) -> Plot {
    let state = p.details.state.as_ref();
    let trigger = state.and_then(|s| s["triggerNote"].as_u64()).unwrap_or(36) as u8;
    let source = state.and_then(|s| s.get("slices"));
    let count = source.and_then(|s| {
        s.as_array()
            .map(Vec::len)
            .or_else(|| s["grid"].as_u64().map(|n| n as usize))
    });
    let Some(count) = count else {
        let sensitivity = source
            .and_then(|s| s["onset"]["sensitivity"].as_f64())
            .unwrap_or(0.5);
        let mut plot = Plot::new(
            "Onset detection",
            format!(
                "Automatic slices · first key {}",
                crate::piano::layout::note_name(trigger)
            ),
        );
        plot.x = vec![(0., "Less sensitive".into()), (1., "More sensitive".into())];
        plot.regions.push(Region {
            label: format!("Sensitivity {:.0}%", sensitivity * 100.),
            color: 0,
            rect: [0., 0.3, sensitivity as f32, 0.4],
        });
        return plot;
    };
    let mut plot = Plot::new(
        "Slice triggers",
        format!(
            "{count} slices · {}",
            state
                .and_then(|s| s["playMode"].as_str())
                .unwrap_or("oneshot")
        ),
    );
    plot.y = vec![(0., "2×".into()), (0.5, "1×".into()), (1., "0".into())];
    for i in 0..count.min(64) {
        let key = trigger.saturating_add(i as u8);
        let level = source
            .and_then(|s| s.as_array())
            .and_then(|s| s.get(i))
            .and_then(|s| s["level"].as_f64())
            .unwrap_or(1.)
            * p.v("level");
        plot.regions.push(Region {
            label: crate::piano::layout::note_name(key),
            color: i % 2,
            rect: [
                i as f32 / count as f32,
                (1. - level / 2.).max(0.) as f32,
                1. / count as f32,
                (level / 2.).min(1.) as f32,
            ],
        });
        if i % count.div_ceil(8) == 0 {
            plot.x.push((
                (i as f32 + 0.5) / count as f32,
                crate::piano::layout::note_name(key),
            ));
        }
    }
    plot
}
