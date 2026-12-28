use super::finish_mix;
use crate::stems::audio_file::{deinterleave_stereo, read_audio_stereo, write_mix_wav_f32_atomic};
use acemusic_mlx::{
    master_stereo_48k_in_place, MasteringStats, DEFAULT_CEILING_DBTP, DEFAULT_TARGET_LUFS,
    SAMPLE_RATE,
};
use oxitone_dsp::oversample::{lowpass_taps, TAPS};

// Independent f64 convolution, with both tails and no processing blocks.
fn true_peak_dbfs(channel: &[f32]) -> f64 {
    let taps = lowpass_taps();
    let mut impulse = [0.; 3 * TAPS - 2];
    for (i, a) in taps.iter().enumerate() {
        for (j, b) in taps.iter().enumerate() {
            impulse[2 * i + j] += 4. * a * b;
        }
    }
    let mut out = vec![0.; channel.len() * 4 + impulse.len()];
    for (i, &s) in channel.iter().enumerate() {
        if s != 0. {
            for (dst, k) in out[4 * i..].iter_mut().zip(&impulse) {
                *dst += k * f64::from(s);
            }
        }
    }
    let peak = out.into_iter().map(f64::abs).fold(0., f64::max);
    20. * peak.log10()
}

fn transient() -> Vec<f32> {
    let mut pcm = vec![0.; SAMPLE_RATE as usize * 2];
    for frame in 23_970..24_030 {
        // A short fs/4 burst sampled between its extrema.
        let s = if frame % 4 < 2 { 0.55 } else { -0.55 };
        pcm[2 * frame] = -s * 2.0f32.powi(-20);
        pcm[2 * frame + 1] = s;
    }
    pcm
}

#[test]
fn mastered_wav_obeys_the_intersample_ceiling_in_both_channels() {
    for swap in [false, true] {
        let mut pcm = transient();
        if swap {
            for pair in pcm.as_chunks_mut::<2>().0 {
                pair.swap(0, 1);
            }
        }
        let mut stats =
            master_stereo_48k_in_place(&mut pcm, DEFAULT_TARGET_LUFS, DEFAULT_CEILING_DBTP);
        let original_peak = stats.peak_after_dbfs;
        assert!(original_peak <= DEFAULT_CEILING_DBTP);
        let frames = pcm.len() / 2;
        let (before, _) = deinterleave_stereo(&pcm).unwrap();
        let initial_tp = true_peak_dbfs(&before[..frames]).max(true_peak_dbfs(&before[frames..]));
        assert!(initial_tp > 0.);
        let initial_gain = stats.applied_gain_db;
        finish_mix(&mut pcm, frames, SAMPLE_RATE, Some(&mut stats)).unwrap();
        let (for_splitter, _) = deinterleave_stereo(&pcm).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("master.wav");
        write_mix_wav_f32_atomic(&path, &pcm, SAMPLE_RATE).unwrap();
        let (channels, frames, rate) = read_audio_stereo(&path).unwrap();
        assert_eq!((frames, rate), (SAMPLE_RATE as usize, SAMPLE_RATE));
        assert_eq!(channels, for_splitter);
        let peak = true_peak_dbfs(&channels[..frames]).max(true_peak_dbfs(&channels[frames..]));
        eprintln!("ACE burst swap={swap} original sample={original_peak} dBFS original TP={initial_tp} delivered={peak} dBTP");
        assert!(peak <= f64::from(DEFAULT_CEILING_DBTP), "true peak {peak}");
        // The 48-tap delivery estimate is 0.0032 dB higher for this burst.
        assert!(peak > f64::from(DEFAULT_CEILING_DBTP) - 0.005);
        let sample_peak = channels.iter().map(|x| x.abs()).fold(0_f32, f32::max);
        let delivery_db = 20. * (f64::from(sample_peak) * 0.78651333 / 0.55).log10();
        assert!((-1.001..=-1.).contains(&delivery_db));
        let gain = stats.applied_gain_db - initial_gain;
        assert!((f64::from(gain) - (peak - initial_tp)).abs() < 1e-5);
        assert!((stats.peak_after_dbfs - original_peak - gain).abs() < 1e-5);
        for (a, b) in before.iter().zip(&channels) {
            let expected = f64::from(*a) * 10_f64.powf(f64::from(gain) / 20.);
            assert!((expected - f64::from(*b)).abs() <= 1e-6 * expected.abs());
        }
        let once = pcm.clone();
        finish_mix(&mut pcm, frames, SAMPLE_RATE, Some(&mut stats)).unwrap();
        assert_eq!(pcm, once);
    }
}

fn stats() -> MasteringStats {
    MasteringStats {
        raw_lufs: -18.,
        target_lufs: -16.,
        applied_gain_db: 2.,
        peak_after_dbfs: -2.,
    }
}

#[test]
fn short_tail_and_interpolation_across_blocks_are_included() {
    for frames in [2, 1025, 2047, 2048, 2049] {
        let mut pcm = vec![0.; 2 * frames];
        pcm[2 * frames - 3] = 0.88;
        pcm[2 * frames - 1] = 0.88;
        finish_mix(&mut pcm, frames, SAMPLE_RATE, Some(&mut stats())).unwrap();
        let right: Vec<_> = pcm.as_chunks::<2>().0.iter().map(|pair| pair[1]).collect();
        let measured = true_peak_dbfs(&right);
        assert!(
            (-1.001..=-1.).contains(&measured),
            "frames {frames}: {measured}"
        );
        assert!(pcm.as_chunks::<2>().0.iter().all(|pair| pair[0] == 0.));
    }
}

#[test]
fn no_gain_change_for_quiet_masters_or_unmastered_pcm() {
    for mut pcm in [vec![0.; 8], vec![0.2, -0.1, -0., 2_f32.powi(-34)]] {
        let mut meta = stats();
        let before: Vec<_> = pcm.iter().map(|s| s.to_bits()).collect();
        let frames = pcm.len() / 2;
        finish_mix(&mut pcm, frames, SAMPLE_RATE, Some(&mut meta)).unwrap();
        assert_eq!(before, pcm.iter().map(|s| s.to_bits()).collect::<Vec<_>>());
        assert_eq!(meta.applied_gain_db, 2.);
        assert_eq!(meta.peak_after_dbfs, -2.);
    }
    let mut raw = [1.25, -1.5];
    finish_mix(&mut raw, 1, SAMPLE_RATE, None).unwrap();
    assert_eq!(raw, [1.25, -1.5]);
}

#[test]
fn reject_bad_generation_before_publication() {
    for (rate, frames, mut pcm) in [
        (44_100, 1, vec![0., 0.]),
        (48_000, 0, vec![]),
        (48_000, 1, vec![0.]),
        (48_000, 1, vec![0.; 4]),
        (48_000, usize::MAX, vec![0., 0.]),
        (48_000, 1, vec![f32::NAN, 0.]),
        (48_000, 1, vec![0., f32::INFINITY]),
    ] {
        assert!(finish_mix(&mut pcm, frames, rate, Some(&mut stats())).is_err());
    }
}
