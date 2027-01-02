use super::{SampleWaveform, WaveformLoop};
use oxitone_core::wire::SampleFormat;
use oxitone_render::{ChannelLayoutAction, PreparedSample, SampleMetadata};
use std::sync::Arc;

fn dummy_sample(left: Vec<f32>, right: Vec<f32>, sample_rate: u32) -> PreparedSample {
    PreparedSample {
        channels: vec![left, right],
        sample_rate,
        loop_points: None,
        musical_length_beats: None,
        metadata: SampleMetadata {
            sha256: "00".repeat(32),
            format: SampleFormat::Wav,
            source_sample_rate: sample_rate,
            source_channels: 2,
            source_bit_depth: Some(16),
            channel_layout_action: ChannelLayoutAction::Kept,
            decoder: None,
        },
    }
}

#[test]
fn source_overview_reuses_only_the_same_prepared_segment_and_releases_pcm() {
    let sample = Arc::new(dummy_sample(
        vec![0.3, -0.7, 1., 0.1],
        vec![0.3, -0.7, 1., 0.1],
        4,
    ));
    let first = SampleWaveform::project(&sample, None);
    assert_eq!(first.overview(2), vec![(-0.7, 0.3), (0., 1.)]);
    assert!(first.overview(0).is_empty());
    assert_eq!(first.overview(4096).len(), 512);
    let reused = SampleWaveform::project(&sample, Some(&first));
    assert!(Arc::ptr_eq(&reused, &first));
    drop(sample);
    assert!(first.source.upgrade().is_none());
    let replacement = Arc::new(dummy_sample(vec![0.], vec![0.], 4));
    let updated = SampleWaveform::project(&replacement, Some(&first));
    assert!(!Arc::ptr_eq(&updated, &first));
    assert_eq!(updated.overview(1), vec![(0., 0.)]);
}

#[test]
fn waveform_extracts_midpoint_peaks_and_handles_window_clamping_and_looping() {
    let left = vec![-0.4, 0.8, 0.2, -0.6];
    let right = vec![-0.2, 0.4, 0.0, -0.8];
    let wf = SampleWaveform::project(&Arc::new(dummy_sample(left, right, 4)), None);
    assert_eq!(wf.frames, 4);
    assert_eq!(wf.peaks.len(), 4);
    assert!((wf.peaks[0].0 - (-0.3)).abs() < 1e-6);
    assert!((wf.peaks[1].1 - 0.6).abs() < 1e-6);

    // Gain scaling clamps to [-1, 1], and past-EOF returns silence when non-looping.
    let one_shot = wf.peaks_for_window(0.0, 2.0, 2.0, None, |u| u, 4);
    assert_eq!(one_shot.len(), 4);
    assert!((one_shot[0].1 - 1.0).abs() < 1e-6);
    assert_eq!(one_shot[2], (0.0, 0.0));
    assert_eq!(one_shot[3], (0.0, 0.0));

    // Looping wraps back to frame 0 for later columns.
    let region = Some(WaveformLoop {
        start: 0,
        end: 4,
        until: 8,
    });
    let looped = wf.peaks_for_window(0.0, 2.0, 1.0, region, |u| u, 4);
    assert_eq!(looped[2], looped[0]);
    assert_eq!(looped[3], looped[1]);

    // This offset puts the tail and the first two frames in the same display column.
    let wrapped = wf.peaks_for_window(0.75, 0.75, 1.0, region, |u| u, 1);
    assert!((wrapped[0].0 + 0.7).abs() < 1e-6);
    assert!((wrapped[0].1 - 0.6).abs() < 1e-6);

    let partial = Some(WaveformLoop {
        start: 1,
        end: 3,
        until: 4,
    });
    let released = wf.peaks_for_window(0.5, 1.0, 1.0, partial, |u| u, 4);
    assert_eq!(released[0], released[2]);
    assert!((released[1].1 - 0.6).abs() < 1e-6);
    assert!((released[3].0 + 0.7).abs() < 1e-6);
}

#[test]
fn native_speed_waveforms_follow_time_while_synced_ones_follow_beats() {
    use crate::playlist::{actions::Clip, edit::ResourceKind};
    // The fixture steps from 120 to 240 BPM at beat 8: this clip is two seconds, then one.
    let project = crate::engine::tests::engine().current.unwrap();
    let mut clip = Clip {
        kind: ResourceKind::Sample,
        id: "scl_any".into(),
        resource: "smp_any".into(),
        track: "trk_other".into(),
        start: 4.,
        source_offset: 0.,
        length: 8.,
        enabled: true,
    };
    let at = |clip: &Clip, synced, u| super::elapsed_fraction(&project, clip, synced)(u);
    assert!((at(&clip, false, 0.5) - 2. / 3.).abs() < 1e-9);
    assert_eq!(at(&clip, true, 0.5), 0.5);
    clip.track = "trk_keys".into();
    assert!((at(&clip, true, 0.5) - 2. / 3.).abs() < 1e-9);
    assert_eq!((at(&clip, true, 0.), at(&clip, true, 1.)), (0., 1.));
}

#[test]
fn section_tempo_is_the_mean_over_its_elapsed_time() {
    let project = crate::engine::tests::engine().current.unwrap();
    assert!((project.mean_bpm(0., 8.) - 120.).abs() < 1e-9);
    assert!((project.mean_bpm(4., 8.) - 160.).abs() < 1e-9);
    assert_eq!(project.mean_bpm(8., 0.), 240.);
}
