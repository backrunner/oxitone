//! The default tier, fixed-rate clock and fractional pitch must agree across hosts.
use oxitone_core::wire::ResampleQuality;
use oxitone_dsp::resample::{
    FixedRatePlan, RationalSincBank, SincResampler, VarispeedReader, SINC_TAPS,
};

#[test]
fn public_readers_use_the_engine_default() {
    assert_eq!(SINC_TAPS, 256);
    assert_eq!(SincResampler::new(2., 128).base_taps(), 256);
    assert_eq!(VarispeedReader::new(4., 128, 48_000., 0.1).base_taps(), 256);
}

#[test]
fn constant_rate_accumulation_tracks_the_exact_frame_clock() {
    let mut reader = SincResampler::new(1.0, 256);
    let step = 44_100.0 / 48_000.0;
    reader.prime_zeros(256);
    let mut produced = 0;
    for _ in 0..200 {
        let done = reader.process(&[0.1; 256], &mut [0.; 320], step);
        assert_eq!(done.consumed, 256);
        produced += done.produced;
    }
    let drift = reader.input_position() - (256. + produced as f64 * step);
    assert!(drift.abs() <= 1e-11, "accumulated {drift} frames of drift");
}

#[test]
fn fractional_pitch_survives_the_rate_smoother() {
    let step = 2_f64.powf(1. / 12.);
    let mut reader = VarispeedReader::new(4., 512, 48_000., 0.1);
    reader.prime_zeros(512, step);
    let mut produced = 0;
    for _ in 0..16 {
        let done = reader.process(&[0.1; 512], &mut [0.; 512]);
        assert_eq!(done.consumed, 512);
        produced += done.produced;
    }
    let drift = reader.position() - (512. + produced as f64 * step);
    assert!(
        drift.abs() <= 1e-11,
        "rate rounding changed position by {drift} frames"
    );
}

#[test]
fn rational_bank_matches_streaming_impulses_and_obeys_its_storage_budget() {
    assert!(RationalSincBank::new(0, 1, usize::MAX).is_none());
    assert!(RationalSincBank::new(1, u32::MAX, 8192).is_none());
    assert!(RationalSincBank::new(147, 160, 128).is_none());
    for (up, down) in [
        (147, 160),
        (160, 147),
        (147, 640),
        (640, 147),
        (11_025, 11_999),
    ] {
        let bank = RationalSincBank::new(up, down, 1 << 20).unwrap();
        assert!(bank.phases <= 512);
        let mut input = [0.0; 4096];
        input[0] = 1.;
        input[131] = -0.5;
        let step = f64::from(down) / f64::from(up);
        let mut reader = SincResampler::new(step, input.len());
        reader.prime_zeros(reader.latency_input_frames(step) as u64);
        let mut out = [0.0; 768];
        assert_eq!(reader.process(&input, &mut out, step).produced, out.len());

        let taps = bank.taps as usize;
        for (i, &reference) in out.iter().enumerate() {
            let time = i * down as usize;
            let first = (time / up as usize) as isize + 1 - taps as isize / 2;
            let phase = (time % up as usize) * bank.phases as usize;
            let row = phase / up as usize;
            let frac = (phase % up as usize) as f64 / f64::from(up);
            let tap = |frame: isize| {
                let k = frame - first;
                if !(0..taps as isize).contains(&k) {
                    return 0.;
                }
                let a = row * taps + k as usize;
                let (x, y) = (bank.weights[a] as f64, bank.weights[a + taps] as f64);
                x + (y - x) * frac
            };
            let diff = tap(0) - 0.5 * tap(131) - reference as f64;
            assert!(diff.abs() < 2e-6, "{up}/{down} frame {i} error {diff}");
        }
    }
}

fn fixed_frames(from: f64, to: f64, block: usize, limit: usize, input: &[f32]) -> Vec<f32> {
    let plan = FixedRatePlan::new(Default::default(), from, to);
    let mut resampler = plan.channel(block);
    let mut frames = Vec::new();
    let mut output = vec![0.0; limit];
    for mut chunk in input.chunks(block) {
        loop {
            let result = resampler.process(chunk, &mut output);
            frames.extend_from_slice(&output[..result.produced]);
            chunk = &chunk[result.consumed..];
            if result.produced < limit {
                assert!(chunk.is_empty());
                break;
            }
        }
    }
    frames
}

#[test]
fn fixed_clock_is_independent_of_packet_boundaries_and_matches_streaming_audio() {
    let input: Vec<_> = (0..4099)
        .map(|n| ((n * 37 % 257) as f32 - 128.) / 128.)
        .collect();
    for (from, to) in [
        (48_000., 44_100.),
        (44_100., 48_000.),
        (192_000., 44_100.),
        (48_000., 192_000.),
        (44_100., 192_000.),
        (48_000., 47_999.75),
        (48_000., 48_000.),
    ] {
        let full = fixed_frames(from, to, input.len(), 20_000, &input);
        assert_eq!(fixed_frames(from, to, 31, 7, &input), full);
        let step = from / to;
        let mut reader = SincResampler::new(step, input.len());
        reader.prime_zeros(reader.latency_input_frames(step) as u64);
        let mut reference = vec![0.; 20_000];
        let done = reader.process(&input, &mut reference, step);
        assert_eq!(full.len(), done.produced, "{from} → {to}");
        let max_error = full
            .iter()
            .zip(&reference)
            .map(|(x, y)| (x - y).abs())
            .fold(0.0, f32::max);
        assert!(max_error < 2e-6, "{from} → {to}, peak error {max_error}");
    }
}

// At 192 kHz -> 44.1 kHz, the reduced step is 640/147. These impulses
// sit one 147th of an input frame either side of an exact output position:
// 1637 * 147 = 376 * 640 - 1 and 923 * 147 = 212 * 640 + 1.
// At the outer tap this puts the lookup 512/640 = 0.8 cells inside the table.
fn edge_pair(quality: ResampleQuality, mut process: impl FnMut(&[f32], &mut [f32]) -> usize) {
    let half = match quality {
        ResampleQuality::Sinc64 => 32,
        ResampleQuality::Sinc256 => 128,
        ResampleQuality::Sinc512 => 256,
    };
    let mut impulse = |index, frame| {
        let mut input = vec![0.; 4096];
        input[index] = 1.;
        let mut output = vec![0.; 768];
        assert!(process(&input, &mut output) > frame);
        output[frame]
    };
    let last = impulse(1637, 376 - half);
    let first = impulse(923, 212 + half);
    assert!(first.abs() > 1e-10);
    assert!(
        (last - first).abs() < first.abs() * 2e-6,
        "{quality:?}: {last} vs {first}"
    );
}

#[test]
fn streaming_keeps_the_final_fractional_sinc_interval() {
    let step = 192_000. / 44_100.;
    for quality in [
        ResampleQuality::Sinc64,
        ResampleQuality::Sinc256,
        ResampleQuality::Sinc512,
    ] {
        edge_pair(quality, |input, output| {
            let mut stream = SincResampler::with_quality(quality, step, input.len());
            stream.prime_zeros(stream.latency_input_frames(step) as u64);
            stream.process(input, output, step).produced
        });
    }
}

#[test]
fn precomputed_clocks_keep_the_final_fractional_sinc_interval() {
    for quality in [
        ResampleQuality::Sinc64,
        ResampleQuality::Sinc256,
        ResampleQuality::Sinc512,
    ] {
        let plan = FixedRatePlan::new(quality, 192_000., 44_100.);
        edge_pair(quality, |input, output| {
            plan.channel(input.len()).process(input, output).produced
        });
    }
}

#[test]
fn device_bank_keeps_the_final_fractional_sinc_interval() {
    let bank = RationalSincBank::new(147, 640, 1 << 20).unwrap();
    let taps = bank.taps as usize;
    let row = |frame: usize| frame * 640 % 147 * taps;
    let last = bank.weights[row(376 - SINC_TAPS / 2) + taps - 1];
    let first = bank.weights[row(212 + SINC_TAPS / 2)];
    assert!(first.abs() > 1e-10);
    assert_eq!(last, first);
}
