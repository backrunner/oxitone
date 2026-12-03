//! Universal & discrete (binary / multi-state enum) parameter automation tests at runtime.
use crate::common::*;
use oxitone_core::{
    beat::Beat,
    wire::{
        AutomationLaneSpec, AutomationPoint, AutomationSourceSpec, AutomationTarget, Curve,
        CurveKind, ParameterScope,
    },
};

fn rms(samples: &[f32]) -> f64 {
    (samples
        .iter()
        .map(|&v| f64::from(v) * f64::from(v))
        .sum::<f64>()
        / samples.len() as f64)
        .sqrt()
}

fn step_lane(
    id: &str,
    entity_id: &str,
    parameter_id: &str,
    scope: ParameterScope,
    points: &[(i64, u32, f64)],
) -> AutomationLaneSpec {
    AutomationLaneSpec {
        id: id.into(),
        target: AutomationTarget {
            entity_id: entity_id.into(),
            parameter_id: parameter_id.into(),
            scope: Some(scope),
        },
        source: AutomationSourceSpec::Curve {
            interpolation: CurveKind::Step,
            points: points
                .iter()
                .map(|&(num, den, value)| AutomationPoint {
                    beat: Beat::new(num, den).unwrap(),
                    value,
                    curve: Some(Curve::Step {}),
                })
                .collect(),
        },
        combine: None,
        priority: None,
        playback: None,
        loop_spec: None,
        last_beat: None,
    }
}

#[test]
fn binary_and_multi_discrete_plugin_automation_steps_accurately_in_render() {
    // 1. Binary automation: isolator `lowKill` toggles 0 -> 1 -> 0 on a low bass note (E2 = 82.4 Hz).
    let mut s = base_snapshot();
    s.tracks.push(track("trk_a", &["chn_a"], &["pcl_a"], &[]));
    s.patterns.push(pattern(
        "pat_a",
        (4, 1),
        vec![note(40, (0, 1), (4, 1), 0.9)],
    ));
    s.pattern_clips
        .push(pattern_clip("pcl_a", "pat_a", "trk_a", (0, 1), (4, 1)));
    let mut iso = effect_ref("oxitone.isolator", &[("lowHz", 350.)]);
    iso.instance_id = Some("ins_iso".into());
    s.channels.push(channel(
        "chn_a",
        "mix_master",
        wavetable_ref(&[]),
        vec![iso],
    ));
    s.mixer_channels
        .push(mixer_channel("mix_master", vec![], vec![]));
    // Kill low band during beat 1..2 (frames 24000..48000 at 120 BPM / 48 kHz).
    s.automation.push(step_lane(
        "auto_kill",
        "ins_iso",
        "lowKill",
        ParameterScope::Plugin,
        &[(0, 1, 0.0), (1, 1, 1.0), (2, 1, 0.0)],
    ));
    let mut g = crate::graph(&s);
    let left = crate::render(&mut g, 72_000);
    let active_rms = rms(&left[4_000..20_000]);
    let killed_rms = rms(&left[28_000..44_000]);
    let restored_rms = rms(&left[52_000..68_000]);
    assert!(
        killed_rms < active_rms * 0.45 && restored_rms > killed_rms * 1.5,
        "binary lowKill automation failed: active={active_rms}, killed={killed_rms}, restored={restored_rms}"
    );

    // 2. Multi-discrete 3-state enum automation: pitch-shifter `mode` steps 0 (Pitch) -> 1 (Tune Hz) -> 2 (Shift Hz).
    let mut ps_snap = base_snapshot();
    ps_snap
        .tracks
        .push(track("trk_a", &["chn_a"], &["pcl_a"], &[]));
    ps_snap.patterns.push(pattern(
        "pat_a",
        (4, 1),
        vec![note(60, (0, 1), (4, 1), 0.9)],
    ));
    ps_snap
        .pattern_clips
        .push(pattern_clip("pcl_a", "pat_a", "trk_a", (0, 1), (4, 1)));
    let mut ps = effect_ref(
        "oxitone.pitch-shifter",
        &[
            ("semitones", 12.),
            ("sourceHz", 440.),
            ("targetHz", 220.),
            ("shiftHz", 350.),
        ],
    );
    ps.instance_id = Some("ins_ps".into());
    ps_snap
        .channels
        .push(channel("chn_a", "mix_master", wavetable_ref(&[]), vec![ps]));
    ps_snap
        .mixer_channels
        .push(mixer_channel("mix_master", vec![], vec![]));
    // Reference without mode automation (stays in mode 0 = Pitch).
    let mut ref_g = crate::graph(&ps_snap);
    let ref_l = crate::render(&mut ref_g, 72_000);

    // Automate mode: 0.0 -> Pitch, 0.5 -> Tune Hz, 1.0 -> Shift Hz.
    ps_snap.automation.push(step_lane(
        "auto_mode",
        "ins_ps",
        "mode",
        ParameterScope::Plugin,
        &[(0, 1, 0.0), (1, 1, 0.5), (2, 1, 1.0)],
    ));
    let mut auto_g = crate::graph(&ps_snap);
    let auto_l = crate::render(&mut auto_g, 72_000);
    assert!(auto_l.iter().all(|v| v.is_finite()));
    let diff_beat0: f32 = ref_l[4_000..20_000]
        .iter()
        .zip(&auto_l[4_000..20_000])
        .map(|(a, b)| (a - b).abs())
        .fold(0., f32::max);
    let diff_beat1: f32 = ref_l[28_000..44_000]
        .iter()
        .zip(&auto_l[28_000..44_000])
        .map(|(a, b)| (a - b).abs())
        .fold(0., f32::max);
    let diff_beat2: f32 = ref_l[52_000..68_000]
        .iter()
        .zip(&auto_l[52_000..68_000])
        .map(|(a, b)| (a - b).abs())
        .fold(0., f32::max);
    assert!(
        diff_beat0 < 1e-6,
        "beat 0 should match mode 0: {diff_beat0}"
    );
    assert!(
        diff_beat1 > 0.05,
        "beat 1 should switch to Tune Hz: {diff_beat1}"
    );
    assert!(
        diff_beat2 > 0.05,
        "beat 2 should switch to Shift Hz: {diff_beat2}"
    );
}
