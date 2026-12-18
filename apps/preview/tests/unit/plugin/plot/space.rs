use super::{
    dispatch::{Diagram, Input, Plot},
    effects::time::build,
    tests::details,
};
use crate::plugin::appearance::Device;

fn plots(id: &str, values: &[(&str, f64)]) -> Vec<Plot> {
    let plugin = oxitone_mixer::plugin_by_id(id).unwrap();
    let mut d = details(plugin.descriptor().clone());
    for &(id, v) in values {
        let p = d.parameters.iter_mut().find(|p| p.spec.id == id).unwrap();
        p.value = v;
        p.explicit = true;
    }
    build(&Input {
        details: &d,
        sample_rate: 48_000.,
    })
}

#[test]
fn every_bundled_device_has_a_family_but_external_implementations_use_fallback() {
    let devices = oxitone_mixer::builtin_effect_plugins()
        .into_iter()
        .chain(oxitone_mixer::builtin_visualizer_plugins())
        .map(|p| p.descriptor().clone())
        .chain(
            oxitone_instruments::builtin_plugins()
                .into_iter()
                .map(|p| p.descriptor().clone()),
        );
    for d in devices {
        let id = &d.plugin_id;
        assert_ne!(
            Device::for_plugin(id, &d.plugin_version, true),
            Device::External,
            "{id}"
        );
        assert_eq!(
            Device::for_plugin(id, &d.plugin_version, false),
            Device::External
        );
        assert_eq!(Device::for_plugin(id, "1.0.1", true), Device::External);
    }
}

#[test]
fn reverb_room_and_high_frequency_decay_follow_the_same_source() {
    let settings = [
        ("decaySeconds", 3.5),
        ("predelayMs", 40.),
        ("width", 1.5),
        ("damping", 0.75),
    ];
    let p = plots("oxitone.reverb", &settings);
    assert_eq!(p[0].diagram, Diagram::Room { width: 1.5 });
    let h = &p[0].handles[0];
    assert!((h.x.as_ref().unwrap().range.value(h.position.0 as f64) - 3.5).abs() < 1e-5);
    assert_eq!(h.position.1, 0.25);
    let curves = &p[1].traces;
    assert_eq!(
        p[1].diagram,
        Diagram::Decay {
            start: (0.04 / 3.54) as f32
        }
    );
    assert!((curves[1].points[0].0 - 0.04 / 3.54).abs() < 1e-6);
    assert!(curves[0]
        .points
        .windows(2)
        .all(|p| p[0].0 >= p[1].0 && p[0].1 > p[1].1));
    let (hz, seconds) = oxitone_mixer::effects::space::reverb::damping_target(3.5, 0.75, 48_000.);
    assert_eq!(hz, 4000.);
    assert!(seconds > 0. && seconds < 3.5);
    assert!((curves[1].points.last().unwrap().0 as f64 - (seconds + 0.04) / 3.54).abs() < 1e-6);
    let open = plots("oxitone.reverb", &[("damping", 0.)]);
    assert!(open[1].traces[0].points.iter().all(|p| p.0 == 1.));
}

#[test]
fn stereo_repeats_accumulate_offset_on_right_passes_only() {
    for ping in [false, true] {
        let p = plots(
            "oxitone.delay",
            &[
                ("pingPong", u8::from(ping) as f64),
                ("stereoOffset", 0.2),
                ("feedback", 0.5),
            ],
        );
        let echo = &p[0];
        assert_eq!(echo.diagram, Diagram::Echoes);
        let left = &echo.traces[0].points;
        let right = &echo.traces[1].points;
        let handle = &echo.handles[0];
        let gain = handle.y.as_ref().unwrap().range;
        let level = |v| 1. - gain.fraction(v) as f32;
        assert!((gain.value(1. - handle.position.1 as f64) - 0.5).abs() < 1e-6);
        assert_eq!(left[0], (0.1, 0.));
        if ping {
            assert_eq!(right[0], (0.22, level(0.5)));
            assert_eq!(left[1], (0.32, level(0.25)));
            assert_eq!(handle.position, right[0]);
        } else {
            assert_eq!(right[0], (0.12, 0.));
            assert_eq!(right[1], (0.24, level(0.5)));
            assert_eq!(handle.position, right[1]);
        }
        let offset = handle
            .x
            .as_ref()
            .unwrap()
            .range
            .value(handle.position.0 as f64);
        assert!((offset - 0.2).abs() < 1e-6);
    }
}
