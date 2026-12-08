use super::*;
#[test]
fn full_scale_bin_centered_sines_keep_their_level_including_antiphase_stereo() {
    for hz in [187.5, 1500.] {
        let length = 8192;
        let pcm: Vec<f32> = (0..length)
            .map(|i| (std::f32::consts::TAU * hz * i as f32 / 48000.).sin())
            .collect();
        let inverse: Vec<_> = pcm.iter().map(|v| -v).collect();
        for right in [&pcm, &inverse] {
            let mut s = Spectrum::new(48_000, length as u64, 16, &mut FftPlanner::new());
            for (l, r) in pcm.chunks(73).zip(right.chunks(73)) {
                s.push(l, r);
            }
            s.finish();
            let band = if hz < 250. { 1 } else { 3 };
            let (peaks, columns) = s.band_peaks(48_000);
            assert!(peaks[band].unwrap().abs() < 0.02, "{hz} Hz: {peaks:?}");
            assert!(columns[8][band].unwrap().abs() < 0.02);
        }
    }
}
