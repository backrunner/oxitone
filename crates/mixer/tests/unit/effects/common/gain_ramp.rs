use super::*;
use crate::effects::common::peak_window::PeakWindow;

/// Run a limiter gain computer over `input`: hold the peak, turn it into a gain, ramp it.
fn limit(input: &[f32], lookahead: usize, ceiling: f32) -> (Vec<f32>, Vec<f32>) {
    let mut peaks = PeakWindow::new(lookahead);
    let mut ramp = GainRamp::new(lookahead);
    let mut delay = vec![0f32; lookahead];
    let (mut gains, mut output) = (Vec::new(), Vec::new());
    for (n, &x) in input.iter().enumerate() {
        let target = (ceiling / peaks.next(x.abs()).max(1e-12)).min(1.0);
        let gain = ramp.next(target);
        let slot = n % lookahead;
        output.push(delay[slot] * gain);
        delay[slot] = x;
        gains.push(gain);
    }
    (gains, output)
}

#[test]
fn a_single_peak_is_met_by_a_ramp_that_never_steps() {
    let lookahead = 240;
    let mut input = vec![0.1f32; 2_000];
    input[1_000] = 2.0;
    let (gains, output) = limit(&input, lookahead, 1.0);
    // The peak leaves the delay at 1000 + lookahead, held to the ceiling.
    assert!((output[1_000 + lookahead] - 1.0).abs() < 1e-4);
    assert!(output.iter().all(|y| y.abs() <= 1.0 + 1e-6));
    // The largest change between two samples is a small part of the whole reduction.
    let step = gains
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0f32, f32::max);
    assert!(
        step < 0.5 * 4.0 / lookahead as f32,
        "largest gain step {step}"
    );
    // The gain is back at unity once the peak has left both the window and the ramp.
    assert_eq!(gains[1_000 + 2 * lookahead + 2], 1.0);
}

#[test]
fn dense_peaks_never_pass_the_ceiling() {
    let lookahead = 96;
    // A deterministic noisy burst with peaks of many sizes.
    let mut state = 0x2545_f491_u32;
    let input: Vec<f32> = (0..20_000)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let unit = state as f32 / u32::MAX as f32 * 2.0 - 1.0;
            unit * unit * unit * 4.0
        })
        .collect();
    let (gains, output) = limit(&input, lookahead, 0.5);
    assert!(output.iter().all(|y| y.abs() <= 0.5 + 1e-6));
    assert!(gains.iter().all(|g| (0.0..=1.0).contains(g)));
}
