use super::{SampleWaveform, WaveformLoop};
use oxitone_core::wire::SampleFormat;
use oxitone_render::{ChannelLayoutAction, PreparedSample, SampleMetadata};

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
fn waveform_extracts_midpoint_peaks_and_handles_window_clamping_and_looping() {
    let left = vec![-0.4, 0.8, 0.2, -0.6];
    let right = vec![-0.2, 0.4, 0.0, -0.8];
    let wf = SampleWaveform::from_prepared(&dummy_sample(left, right, 4));
    assert_eq!(wf.frames, 4);
    assert_eq!(wf.peaks.len(), 4);
    assert!((wf.peaks[0].0 - (-0.3)).abs() < 1e-6);
    assert!((wf.peaks[1].1 - 0.6).abs() < 1e-6);

    // Gain scaling clamps to [-1, 1], and past-EOF returns silence when non-looping.
    let one_shot = wf.peaks_for_window(0.0, 2.0, 2.0, None, 4);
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
    let looped = wf.peaks_for_window(0.0, 2.0, 1.0, region, 4);
    assert_eq!(looped[2], looped[0]);
    assert_eq!(looped[3], looped[1]);

    // This offset puts the tail and the first two frames in the same display column.
    let wrapped = wf.peaks_for_window(0.75, 0.75, 1.0, region, 1);
    assert!((wrapped[0].0 + 0.7).abs() < 1e-6);
    assert!((wrapped[0].1 - 0.6).abs() < 1e-6);

    let partial = Some(WaveformLoop {
        start: 1,
        end: 3,
        until: 4,
    });
    let released = wf.peaks_for_window(0.5, 1.0, 1.0, partial, 4);
    assert_eq!(released[0], released[2]);
    assert!((released[1].1 - 0.6).abs() < 1e-6);
    assert!((released[3].0 + 0.7).abs() < 1e-6);
}
