use super::waveform;

#[test]
fn decimation_preserves_extrema_in_sample_order_and_both_endpoints() {
    let mut frames = vec![[0.; 2]; 2001];
    for (i, v) in [
        (0, 0.2),
        (2, -1.),
        (4, 0.6),
        (501, 1.),
        (505, -0.7),
        (2000, -0.4),
    ] {
        frames[i][0] = v;
    }
    for width in [64, 440, 1000, 2048] {
        let points = waveform(&frames, width, |s| s[0]);
        assert!(points.len() <= width * 2 + 2);
        assert!(points.windows(2).all(|pair| pair[0].0 < pair[1].0));
        for i in [0, 2, 4, 501, 505, 2000] {
            assert!(points.contains(&(i as f32 / 2000., frames[i][0])));
        }
    }
}
