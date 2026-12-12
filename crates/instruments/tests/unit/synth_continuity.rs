use super::{testutil::*, AdditiveSynthPlugin, NoiseSynthPlugin, WavetableSynthPlugin};
use oxitone_graph::{ParameterEvent, Plugin, PluginInstance, ProcessContext};

fn patch(plugin: &dyn Plugin, settings: &[(&str, f64)]) -> Box<dyn PluginInstance> {
    let params = settings
        .iter()
        .map(|&(id, v)| (id.to_string(), v))
        .collect();
    create_v3(plugin, &host(), &params, None, None, None).unwrap()
}

#[test]
fn sub_retrigger_during_release_preserves_the_running_sine() {
    let mut synth = patch(
        &WavetableSynthPlugin,
        &[
            ("voiceMode", 1.),
            ("oscA.level", 0.),
            ("oscB.level", 0.),
            ("sub.level", 1.),
            ("sub.octave", 0.),
            ("amp.attack", 0.006),
            ("amp.sustain", 1.),
            ("amp.release", 0.05),
        ],
    );
    let mut blocks = silence(11);
    blocks[0].notes.push(note_on(0, 30, 0.95));
    blocks[6].notes.push(note_off(0, 30));
    blocks[9].notes.push(note_on(64, 33, 0.65));
    let (pcm, _) = run(&mut synth, &blocks);
    let at = 9 * FRAMES + 64;
    assert!(pcm[at - 1].abs() > 0.2);
    let jump = pcm[at - 1..]
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0., f32::max);
    assert!(jump < 0.01, "discontinuity {jump}");
}

#[test]
fn lfo_one_drives_audio_rate_routes_without_a_direct_destination() {
    let mut synth = patch(
        &WavetableSynthPlugin,
        &[
            ("lfo.phase", 0.25),
            ("mod.0.source", 1.),
            ("mod.0.target", 9.),
            ("mod.0.amount", 1.),
        ],
    );
    let mut blocks = silence(4);
    blocks[0].notes.push(note_on(0, 60, 1.));
    let (l, r) = run(&mut synth, &blocks);
    assert!(rms(&r) > 0.1 && rms(&l) < rms(&r) * 0.01);
}

fn render_split(
    plugin: &dyn Plugin,
    settings: &[(&str, f64)],
    parameter_id: &str,
    block: usize,
) -> Vec<f32> {
    let mut synth = patch(plugin, settings);
    let mut l = vec![0.; 4096];
    let mut r = vec![0.; 4096];
    for start in (0..l.len()).step_by(block) {
        let end = (start + block).min(l.len());
        let notes = [note_on(17, 60, 0.85)];
        let events = [
            ParameterEvent {
                frame_offset: 23,
                parameter_id,
                value: 1600.,
            },
            ParameterEvent {
                frame_offset: 29,
                parameter_id: "pan",
                value: 0.65,
            },
        ];
        synth.process(&mut ProcessContext {
            frames: end - start,
            sample_rate: 48000.,
            inputs: &[],
            outputs: &mut [&mut l[start..end], &mut r[start..end]],
            note_events: if start == 0 { &notes } else { &[] },
            parameter_events: if start == 0 { &events } else { &[] },
            sidechain: None,
            transport: None,
        });
    }
    l.extend(r);
    l
}

#[test]
fn controls_follow_voice_time_across_host_splits() {
    for (plugin, params, id) in [
        (
            &WavetableSynthPlugin as &dyn Plugin,
            [("filterEnv.amount", 24.), ("filter.cutoff", 400.)],
            "filter.cutoff",
        ),
        (
            &NoiseSynthPlugin,
            [("lfo.cutoff", 12.), ("filter.cutoff", 400.)],
            "filter.cutoff",
        ),
        (
            &AdditiveSynthPlugin,
            [("harmonicDecay", 0.6), ("formant.depth", 0.8)],
            "formant.center",
        ),
    ] {
        let a = render_split(plugin, &params, id, 128);
        let b = render_split(plugin, &params, id, 47);
        assert!(rms(&a) > 0.001);
        let diff = a
            .iter()
            .zip(b)
            .map(|(a, b)| (a - b).abs())
            .fold(0., f32::max);
        assert!(
            diff < 1e-6,
            "{}: max difference {diff}",
            plugin.descriptor().plugin_id
        );
    }
}

#[test]
fn turning_off_phase_modulation_restores_the_unwarped_spectrum() {
    let render = |fm: f64| {
        let mut synth = patch(
            &WavetableSynthPlugin,
            &[("fm", fm), ("filter.cutoff", 16000.)],
        );
        let mut blocks = silence(14);
        blocks[0].notes.push(note_on(0, 72, 1.));
        blocks[6].params.push(ParameterEvent {
            frame_offset: 0,
            parameter_id: "fm",
            value: 0.,
        });
        run(&mut synth, &blocks).0
    };
    // Once the filter settles the held saw must recover its original harmonics.
    let dry = render(0.);
    let wet = render(0.35);
    let error = dry
        .iter()
        .zip(wet)
        .skip(10 * FRAMES)
        .map(|(a, b)| (a - b).abs())
        .fold(0., f32::max);
    assert!(error < 1e-5, "stale mip after FM automation: {error}");
}
