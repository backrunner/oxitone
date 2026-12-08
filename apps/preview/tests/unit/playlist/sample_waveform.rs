use super::SampleWaveform;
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
    let one_shot = wf.peaks_for_window(0.0, 2.0, 2.0, false, 4);
    assert_eq!(one_shot.len(), 4);
    assert!((one_shot[0].1 - 1.0).abs() < 1e-6);
    assert_eq!(one_shot[2], (0.0, 0.0));
    assert_eq!(one_shot[3], (0.0, 0.0));

    // Looping wraps back to frame 0 for later columns.
    let looped = wf.peaks_for_window(0.0, 2.0, 1.0, true, 4);
    assert_eq!(looped[2], looped[0]);
    assert_eq!(looped[3], looped[1]);
}
