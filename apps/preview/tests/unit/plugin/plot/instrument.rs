//! Focused diagram accuracy tests for instrument envelopes, drumkit pad maps, and filter plots.
use crate::plugin::plot::dispatch::{build, Input};
use crate::plugin::plot::tests::details;

#[test]
fn noise_sweep_preview_tracks_cutoff_fade_and_independent_low_cut() {
    let mut noise = details(oxitone_instruments::noise::descriptor().clone());
    let plots = |details: &crate::plugin::details::PluginDetails| {
        super::instruments::noise::build(&Input {
            details,
            sample_rate: 48_000.,
        })
    };
    for (id, value) in [
        ("filter.cutoff", 200.),
        ("sweep.enabled", 1.),
        ("sweep.toHz", 14000.),
        ("sweep.fade", -1.),
    ] {
        noise
            .parameters
            .iter_mut()
            .find(|p| p.spec.id == id)
            .unwrap()
            .value = value;
    }
    let p = plots(&noise);
    let cutoff = &p[1].traces[0].points;
    assert!(cutoff[0].1 - cutoff[256].1 > 0.5);
    assert_eq!(p[1].traces[1].points[0].1, 0.);
    assert_eq!(p[1].traces[1].points[256].1, 1.);
    noise
        .parameters
        .iter_mut()
        .find(|p| p.spec.id == "filter.type")
        .unwrap()
        .value = 3.;
    let p = plots(&noise);
    assert_eq!(p[1].traces.len(), 1);
    assert!(p[0].handles.is_empty());
    assert_eq!(p[0].traces[0].points, p[0].traces[1].points);
    noise
        .parameters
        .iter_mut()
        .find(|p| p.spec.id == "filter.lowCutHz")
        .unwrap()
        .value = 300.;
    assert!(plots(&noise)[0].traces[1].points[0].1 > 0.95);
}

#[test]
fn noise_filter_handle_follows_the_colored_response_including_low_cut() {
    let mut noise = details(oxitone_instruments::noise::descriptor().clone());
    for (id, value) in [
        ("filter.type", 0.),
        ("filter.cutoff", (20_f64 * 20_000.).sqrt()),
        ("filter.resonance", 0.15),
        ("color", 1.),
    ] {
        noise
            .parameters
            .iter_mut()
            .find(|p| p.spec.id == id)
            .unwrap()
            .value = value;
    }
    let mut heights = Vec::new();
    for low_cut in [0., 1000.] {
        noise
            .parameters
            .iter_mut()
            .find(|p| p.spec.id == "filter.lowCutHz")
            .unwrap()
            .value = low_cut;
        let plots = super::instruments::noise::build(&Input {
            details: &noise,
            sample_rate: 48_000.,
        });
        let spectrum = &plots[0];
        assert_eq!(spectrum.handles.len(), 1);
        let handle = &spectrum.handles[0];
        assert_eq!(handle.key(), "graph:filter.cutoff:filter.resonance");
        assert_eq!(handle.position, spectrum.traces[1].points[128]);
        heights.push(handle.position.1);
    }
    assert!(heights[1] > heights[0]);
}

#[test]
fn drumkit_pad_map_renders_bounded_role_regions() {
    let engine = crate::engine::tests::engine();
    let project = engine.current.unwrap();
    let d = details(oxitone_instruments::drumkit::descriptor().clone());
    let plots = build(&d, &project);
    assert_eq!(plots.len(), 2);
    assert_eq!(plots[0].regions.len(), 2);
    assert_eq!(plots[1].diagram, super::dispatch::Diagram::KitTone);
    assert!(
        plots[1].regions.is_empty(),
        "role gains use their own faders, never the frequency axis"
    );
    for (_, id) in crate::plugin::plot::graph::kit::ROLES {
        assert!(d
            .parameters
            .iter()
            .any(|p| p.spec.id == id && p.spec.min == 0. && p.spec.max == 2.));
    }
    for region in plots[0].regions.iter().chain(&plots[1].regions) {
        let [x, y, w, h] = region.rect;
        assert!((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y));
        assert!(w >= 0.0 && h >= 0.0 && x + w <= 1.0001 && y + h <= 1.0001);
    }
}

#[test]
fn noise_and_additive_envelopes_preserve_release_and_adsr_damping() {
    let mut noise = details(oxitone_instruments::noise::descriptor().clone());
    for (id, value) in [
        ("amp.attack", 0.05),
        ("amp.decay", 0.05),
        ("amp.release", 0.8),
        ("filterEnv.release", 2.0),
    ] {
        noise
            .parameters
            .iter_mut()
            .find(|p| p.spec.id == id)
            .unwrap()
            .value = value;
    }
    let noise_plots = super::instruments::noise::build(&Input {
        details: &noise,
        sample_rate: 48_000.,
    });
    let env_plot = &noise_plots[1];
    assert_eq!(env_plot.traces[1].points.last().unwrap(), &(1.0, 1.0));
    assert!(env_plot.traces[0].points[4].0 < 0.7);

    let mut add = details(oxitone_instruments::additive::descriptor().clone());
    for (id, value) in [
        ("amp.attack", 0.2),
        ("amp.decay", 0.2),
        ("amp.sustain", 0.6),
        ("amp.release", 0.4),
        ("harmonicDecay", 0.0),
    ] {
        add.parameters
            .iter_mut()
            .find(|p| p.spec.id == id)
            .unwrap()
            .value = value;
    }
    let add_plots = super::instruments::additive::build(&Input {
        details: &add,
        sample_rate: 48_000.,
    });
    let upper = &add_plots[1].traces[1].points;
    assert!(upper[0].1 > 0.99 && upper[256].1 > 0.99);
    assert!(upper.iter().any(|(_, y)| *y < 0.1));
}

#[test]
fn filter_allpass_plots_non_flat_phase_and_tracks_resonance_handle() {
    let mut d = details(
        oxitone_mixer::builtin_effect_plugins()
            .into_iter()
            .find(|p| p.descriptor().plugin_id == "oxitone.filter")
            .unwrap()
            .descriptor()
            .clone(),
    );
    d.parameters
        .iter_mut()
        .find(|p| p.spec.id == "mode")
        .unwrap()
        .value = 4.;
    d.parameters
        .iter_mut()
        .find(|p| p.spec.id == "resonance")
        .unwrap()
        .value = 0.5;
    let low_q = crate::plugin::plot::effects::filter::build(&Input {
        details: &d,
        sample_rate: 48_000.,
    })
    .remove(0);
    let ys: Vec<f32> = low_q.traces[0].points.iter().map(|p| p.1).collect();
    assert!(ys.last().unwrap() - ys.first().unwrap() > 0.8);

    d.parameters
        .iter_mut()
        .find(|p| p.spec.id == "resonance")
        .unwrap()
        .value = 8.;
    let high_q = crate::plugin::plot::effects::filter::build(&Input {
        details: &d,
        sample_rate: 48_000.,
    })
    .remove(0);
    assert!(high_q.handles[0].position.1 < low_q.handles[0].position.1);
}

#[test]
fn extreme_frequency_translation_remains_visible() {
    let mut d = details(
        oxitone_mixer::builtin_effect_plugins()
            .into_iter()
            .find(|p| p.descriptor().plugin_id == "oxitone.frequency-shifter")
            .unwrap()
            .descriptor()
            .clone(),
    );
    for value in [-5000., 5000.] {
        d.parameters
            .iter_mut()
            .find(|p| p.spec.id == "shiftHz")
            .unwrap()
            .value = value;
        let p = Input {
            details: &d,
            sample_rate: 48000.,
        };
        let plot = crate::plugin::plot::effects::color::build(&p).remove(0);
        for trace in plot.traces.iter().filter(|t| !t.label.is_empty()) {
            assert!(trace.points.first().unwrap().1 - trace.points.last().unwrap().1 > 0.2);
        }
    }
}

#[test]
fn shifters_label_the_active_signals_and_show_the_limited_frequency() {
    let plots = |name: &str, params: &[(&str, f64)]| {
        let descriptor = oxitone_mixer::builtin_effect_plugins()
            .into_iter()
            .find(|p| p.descriptor().plugin_id == format!("oxitone.{name}"))
            .unwrap()
            .descriptor()
            .clone();
        let mut d = details(descriptor);
        for (id, value) in params {
            d.parameters
                .iter_mut()
                .find(|p| p.spec.id == *id)
                .unwrap()
                .value = *value;
        }
        let p = Input {
            details: &d,
            sample_rate: 48_000.,
        };
        let plot = crate::plugin::plot::effects::color::build(&p).remove(0);
        (
            plot.traces.into_iter().map(|t| t.label).collect::<Vec<_>>(),
            plot.detail,
        )
    };
    let (labels, detail) = plots(
        "pitch-shifter",
        &[("mode", 1.), ("sourceHz", 100.), ("targetHz", 2400.)],
    );
    assert_eq!(labels, ["Input", "Output"]);
    assert!(detail.contains("100.0 → 400.0 Hz (+24.00 st) · limit"));
    assert_eq!(
        plots("pitch-shifter", &[("mode", 2.)]).0,
        ["Input", "Output"]
    );
    assert_eq!(plots("frequency-shifter", &[]).0, ["Input", "Output"]);
    assert_eq!(
        plots("frequency-shifter", &[("stereoHz", 20.)]).0,
        ["Input", "L", "R"]
    );
}
