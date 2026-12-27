//! A stereo fast path must consume, advance, and round exactly as two mono readers.
use oxitone_core::wire::ResampleQuality;
use oxitone_dsp::resample::VarispeedReader;

fn signal(offset: usize, len: usize, frequency: f64) -> Vec<f32> {
    (offset..offset + len)
        .map(|i| ((i as f64 * frequency).sin() * 0.73) as f32)
        .collect()
}

fn compare_block(
    stereo: &mut [VarispeedReader; 2],
    mono: &mut [VarispeedReader; 2],
    inputs: [&[f32]; 2],
    lengths: [usize; 2],
) -> [usize; 2] {
    let mut actual = lengths.map(|len| vec![3.0; len]);
    let [l, r] = &mut actual;
    let progress = VarispeedReader::process_stereo(stereo, inputs, [l, r]);
    for ch in 0..2 {
        let mut expected = vec![3.0; lengths[ch]];
        let result = mono[ch].process(inputs[ch], &mut expected);
        assert_eq!(progress[ch], result);
        if !inputs[ch].is_empty() && lengths[ch] != 0 {
            assert!(result.consumed > 0 || result.produced > 0);
        }
        assert_eq!(actual[ch], expected);
        assert_eq!(stereo[ch].position(), mono[ch].position());
    }
    progress.map(|p| p.consumed)
}

#[test]
fn paired_resampling_matches_independent_clocks_through_rate_changes_and_wraps() {
    for quality in [
        ResampleQuality::Sinc64,
        ResampleQuality::Sinc256,
        ResampleQuality::Sinc512,
    ] {
        let init = || {
            std::array::from_fn(|_| VarispeedReader::with_quality(quality, 4., 257, 48_000., 1.))
        };
        let (mut stereo, mut mono) = (init(), init());
        for preroll in [None, Some(0), Some(2_048)] {
            for reader in stereo.iter_mut().chain(&mut mono) {
                reader.reset();
                if let Some(n) = preroll {
                    reader.prime_zeros(n, 1.055_523_31);
                } else {
                    reader.snap_rate(1.055_523_31);
                }
            }
            let mut start = 0;
            for rate in [1.055_523_31, 4., 0.713, 1., 2.1, 1.000_003] {
                for reader in stereo.iter_mut().chain(&mut mono) {
                    reader.set_rate(rate);
                }
                for n in [257, 117, 3, 208, 256, 223, 129, 250] {
                    let left = signal(start, n, 0.19);
                    let right = signal(start, n, 0.87);
                    let mut offset = 0;
                    while offset < n {
                        let [a, b] = compare_block(
                            &mut stereo,
                            &mut mono,
                            [&left[offset..], &right[offset..]],
                            [91; 2],
                        );
                        assert_eq!(a, b);
                        offset += a;
                    }
                    start += n;
                }
            }
        }
    }
}

#[test]
fn independent_rates_histories_and_packet_sizes_keep_separate_progress() {
    let init = || std::array::from_fn(|_| VarispeedReader::new(4., 257, 48_000., 1.));
    let (mut stereo, mut mono) = (init(), init());
    for reader in stereo.iter_mut().chain(&mut mono) {
        reader.prime_zeros(1024, 1.057);
    }
    let left = signal(0, 257, 0.087);
    let right = signal(13, 257, 0.113);
    compare_block(&mut stereo, &mut mono, [&left, &right[..85]], [91, 23]);
    compare_block(&mut stereo, &mut mono, [&left, &right], [128; 2]);
    for pair in [&mut stereo, &mut mono] {
        pair[0].prime_zeros(1024, 1.057);
        pair[1].prime_zeros(1024, 1.057);
        pair[1].set_rate(2.0);
    }
    compare_block(&mut stereo, &mut mono, [&left, &right], [128; 2]);
    compare_block(&mut stereo, &mut mono, [&left, &right], [128; 2]);
}
