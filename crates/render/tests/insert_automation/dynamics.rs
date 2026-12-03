//! Beat-sync LFO and external sidechain limiter integration tests across channel/mixer/master inserts.
use super::*;
use oxitone_core::wire::TempoSegment;

#[test]
fn compressor_and_limiter_rate_beats_match_converted_rate_seconds() {
    for id in ["oxitone.compressor", "oxitone.limiter"] {
        for owner in OWNERS {
            let mut by_beats = snapshot(owner);
            let mut by_seconds = snapshot(owner);
            let fx_beats = effect_ref(id, &[("rateBeats", 0.5), ("lfoDepth", 1.0)]);
            let fx_secs = effect_ref(id, &[("rateSeconds", 0.25), ("lfoDepth", 1.0)]);
            if owner == "chn_a" {
                by_beats.channels[0].effect_chain[0] = fx_beats;
                by_seconds.channels[0].effect_chain[0] = fx_secs;
            } else {
                by_beats
                    .mixer_channels
                    .iter_mut()
                    .find(|b| b.id == owner)
                    .unwrap()
                    .inserts[0] = fx_beats;
                by_seconds
                    .mixer_channels
                    .iter_mut()
                    .find(|b| b.id == owner)
                    .unwrap()
                    .inserts[0] = fx_secs;
            }
            assert_eq!(
                render(&mut graph(&by_beats), 8192),
                render(&mut graph(&by_seconds), 8192),
                "{id} on {owner}"
            );
        }
    }
}

#[test]
fn compressor_and_limiter_explicit_seconds_take_precedence_over_beats() {
    for id in ["oxitone.compressor", "oxitone.limiter"] {
        for owner in OWNERS {
            let mut s_both = snapshot(owner);
            let mut s_secs = snapshot(owner);
            let fx_both = effect_ref(
                id,
                &[("rateBeats", 2.0), ("rateSeconds", 0.25), ("lfoDepth", 1.0)],
            );
            let fx_secs = effect_ref(id, &[("rateSeconds", 0.25), ("lfoDepth", 1.0)]);
            for (s, fx) in [(&mut s_both, fx_both), (&mut s_secs, fx_secs)] {
                s.tempo_map.push(TempoSegment {
                    start_beat: beat(1, 1),
                    bpm: 240.,
                    curve: None,
                });
                if owner == "chn_a" {
                    s.channels[0].effect_chain[0] = fx;
                } else {
                    s.mixer_channels
                        .iter_mut()
                        .find(|b| b.id == owner)
                        .unwrap()
                        .inserts[0] = fx;
                }
            }
            assert_eq!(
                render(&mut graph(&s_both), 16384),
                render(&mut graph(&s_secs), 16384),
                "{id} on {owner} should honor explicit seconds over beats",
            );
        }
    }
}

#[test]
fn mixer_bus_sidechain_send_drives_limiter_detector_only() {
    let build = |with_kick: bool| {
        let mut s = base_snapshot();
        s.tracks = vec![
            track("trk_kick", &["chn_kick"], &["pcl_kick"], &[]),
            track("trk_pad", &["chn_pad"], &["pcl_pad"], &[]),
        ];
        s.patterns = vec![
            pattern("pat_kick", (4, 1), vec![note(36, (0, 1), (2, 1), 1.0)]),
            pattern("pat_pad", (4, 1), vec![note(60, (0, 1), (4, 1), 0.7)]),
        ];
        let mut kick_clip = pattern_clip("pcl_kick", "pat_kick", "trk_kick", (0, 1), (4, 1));
        kick_clip.enabled = Some(with_kick);
        s.pattern_clips = vec![
            kick_clip,
            pattern_clip("pcl_pad", "pat_pad", "trk_pad", (0, 1), (4, 1)),
        ];
        s.channels = vec![
            channel("chn_kick", "mix_kick", wavetable_ref(&[]), vec![]),
            channel("chn_pad", "mix_pad", wavetable_ref(&[]), vec![]),
        ];
        let mut kick_bus = mixer_channel("mix_kick", vec![], vec![send("mix_pad", 1.0, true)]);
        kick_bus.master_send_ratio = Some(0.0);
        s.mixer_channels = vec![
            kick_bus,
            mixer_channel(
                "mix_pad",
                vec![effect_ref(
                    "oxitone.limiter",
                    &[
                        ("ceilingDb", -12.0),
                        ("releaseMs", 40.0),
                        ("sidechainGainDb", 6.0),
                    ],
                )],
                vec![],
            ),
        ];
        let mut g = graph(&s);
        render(&mut g, 8192)
    };
    let rms = |xs: &[f32]| (xs.iter().map(|&v| (v as f64).powi(2)).sum::<f64>()).sqrt();
    let quiet_key = build(false);
    let hot_key = build(true);
    assert!(
        rms(&hot_key[1024..4096]) < rms(&quiet_key[1024..4096]) * 0.5,
        "external sidechain must duck pad through oxitone.limiter"
    );
}
