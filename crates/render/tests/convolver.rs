mod common;
use common::*;
use oxitone_render::{builtin_registry, RenderGraph, RenderGraphOptions, SampleStore};

#[test]
fn impulse_resources_work_on_channels_buses_and_master_with_pdc() {
    let directory = out_dir("convolver");
    let mut base = base_snapshot();
    base.samples
        .push(sample_asset(&directory, "smp_ir", &[0.5], (1, 1)));
    base.channels.push(channel(
        "chn_s",
        "mix_bus",
        wavetable_ref(&[("level", 0.1)]),
        vec![],
    ));
    base.tracks
        .push(track("trk_s", &["chn_s"], &["pcl_s"], &[]));
    base.patterns.push(pattern(
        "pat_s",
        (4, 1),
        vec![note(60, (0, 1), (1, 1), 0.3)],
    ));
    base.pattern_clips
        .push(pattern_clip("pcl_s", "pat_s", "trk_s", (0, 1), (4, 1)));
    base.mixer_channels
        .push(mixer_channel("mix_bus", vec![], vec![]));
    base.mixer_channels
        .push(mixer_channel("mix_master", vec![], vec![]));
    let reference = render_frames(&base, 4096);
    for owner in ["chn_s", "mix_bus", "mix_master"] {
        let mut snapshot = base.clone();
        let mut effect = effect_ref("oxitone.convolver", &[]);
        effect.resources = Some([("impulse".into(), "smp_ir".into())].into());
        if owner == "chn_s" {
            snapshot.channels[0].effect_chain.push(effect);
        } else {
            snapshot
                .mixer_channels
                .iter_mut()
                .find(|b| b.id == owner)
                .unwrap()
                .inserts
                .push(effect);
        }
        let wet = render_frames(&snapshot, 4352);
        assert_eq!(wet.2, reference.2 + 256);
        for (a, b) in reference.0.iter().zip(&wet.0[256..]) {
            assert!((a * 0.5 - b).abs() < 2e-6, "{owner}");
        }
        if owner == "chn_s" {
            snapshot.channels[0].effect_chain[0].bypass = Some(true);
        } else {
            snapshot
                .mixer_channels
                .iter_mut()
                .find(|b| b.id == owner)
                .unwrap()
                .inserts[0]
                .bypass = Some(true);
        }
        let dry = render_frames(&snapshot, 4352);
        assert_eq!(dry.2, wet.2);
        for (a, b) in reference.0.iter().zip(&dry.0[256..]) {
            assert!((a - b).abs() < 1e-7);
        }
    }
}

#[test]
fn bad_impulse_binding_is_rejected_before_playback() {
    let mut snapshot = base_snapshot();
    let mut effect = effect_ref("oxitone.convolver", &[]);
    effect.resources = Some([("impulse".into(), "smp_missing".into())].into());
    snapshot
        .mixer_channels
        .push(mixer_channel("mix_master", vec![effect], vec![]));
    let result = RenderGraph::compile(
        &snapshot,
        &builtin_registry().unwrap(),
        &SampleStore::new(None),
        &RenderGraphOptions::default(),
    );
    let error = match result {
        Ok(_) => panic!("missing impulse accepted"),
        Err(e) => e,
    };
    assert_eq!(error.code, oxitone_core::error::codes::INVALID_PROJECT);
}

#[test]
fn cross_rate_resampled_impulse_preserves_unity_convolution_gain() {
    let directory = out_dir("convolver_cross_rate");
    let mut ir = vec![0.0f32; 2048];
    // Smooth bandlimited 48 kHz early-reflection impulse whose integral is 0.5.
    let mut sum = 0.0f64;
    for (i, s) in ir.iter_mut().enumerate().take(64) {
        let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / 64.0).cos();
        *s = w as f32;
        sum += w;
    }
    for s in ir.iter_mut().take(64) {
        *s = (*s as f64 * (0.5 / sum)) as f32;
    }

    let mut snapshot = base_snapshot();
    snapshot
        .samples
        .push(sample_asset(&directory, "smp_ir48", &ir, (1, 1)));
    snapshot.channels.push(channel(
        "chn_s",
        "mix_master",
        wavetable_ref(&[("level", 0.2)]),
        vec![],
    ));
    snapshot
        .tracks
        .push(track("trk_s", &["chn_s"], &["pcl_s"], &[]));
    snapshot.patterns.push(pattern(
        "pat_s",
        (4, 1),
        vec![note(57, (0, 1), (2, 1), 0.5)],
    ));
    snapshot
        .pattern_clips
        .push(pattern_clip("pcl_s", "pat_s", "trk_s", (0, 1), (4, 1)));
    let mut effect = effect_ref("oxitone.convolver", &[]);
    effect.resources = Some([("impulse".into(), "smp_ir48".into())].into());
    snapshot
        .mixer_channels
        .push(mixer_channel("mix_master", vec![effect], vec![]));

    let rms = |buf: &[f32]| -> f64 {
        (buf.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>() / buf.len() as f64).sqrt()
    };

    snapshot.sample_rate = 48_000;
    let out48 = render_frames(&snapshot, 24_000);
    let rms48 = rms(&out48.0[4_000..20_000]);

    snapshot.sample_rate = 96_000;
    let out96 = render_frames(&snapshot, 48_000);
    let rms96 = rms(&out96.0[8_000..40_000]);

    let db_diff = 20.0 * (rms96 / rms48).log10();
    assert!(
        db_diff.abs() < 0.25,
        "96 kHz cross-rate convolver gain drifted by {db_diff:.2} dB (rms48={rms48}, rms96={rms96})"
    );
}
