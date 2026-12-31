use super::*;
use oxitone_render::loudness::FileMeter;

#[test]
fn loudness_tracks_the_file_meter_on_fractional_hops_and_clock_changes() {
    let mut preview = LoudnessState::default();
    for rate in [11_025_u32, 47_999, 48_000, 12_343] {
        let mut file = FileMeter::new(rate, 127);
        let mut start = 0;
        for tick in 1..=31 {
            let end = (tick * rate as usize + 5) / 10;
            let mut signal = vec![0.0; 2 * (end - start)];
            signal[2 * (end - start) - 1] = 0.5;
            let split = signal.len() - 2;
            preview.push(&signal[..split], rate);
            assert_eq!(preview.history.len(), tick - 1, "{rate} Hz at {tick}");
            preview.push(&signal[split..], rate);
            assert_eq!(preview.history.len(), tick);
            for chunk in signal.chunks(2 * 127) {
                let right: Vec<_> = chunk.iter().skip(1).step_by(2).copied().collect();
                file.add_block(&[0.; 127][..right.len()], &right);
            }
            let (momentary, short, integrated, _, _) = preview.metrics();
            assert_eq!(momentary.is_finite(), tick >= 4);
            assert_eq!(short.is_finite(), tick >= 30);
            assert_eq!(integrated, file.finish().2 as f32);
            start = end;
        }
        assert_eq!(file.frames(), start as u64);
    }
}

#[test]
fn finite_intersample_overload_reaches_the_display_in_db() {
    let mut preview = LoudnessState::default();
    let loud = 0.9 * f32::MAX;
    preview.push(&[0., loud, 0., loud], 48_000);
    preview.push(&[0.; 256], 48_000);
    let db = preview.metrics().3;
    assert!(db.is_finite() && db > 770.64, "{db}");
    preview.reset();
    assert_eq!(preview.metrics().3, f32::NEG_INFINITY);
}

#[test]
fn crest_measures_complete_hops_and_clears_on_silence() {
    let mut a = LoudnessState::default();
    let mut b = LoudnessState::default();
    let mut frames = [0.; 2 * 4800];
    frames[17] = 0.5;
    a.push(&frames, 48000);
    for slice in frames.chunks(2 * 127) {
        b.push(slice, 48000);
    }
    assert_eq!(a.metrics().4, b.metrics().4);
    assert!((b.metrics().4 - 10. * 9600_f32.log10()).abs() < 1e-4);
    a.push(&[0.; 2 * 4800], 48000);
    assert!(!a.metrics().4.is_finite());
}
