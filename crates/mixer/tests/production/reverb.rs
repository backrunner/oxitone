//! The reverb tail is judged by what makes a room sound like a room: echoes too dense to count,
//! two unrelated channels, no pitch of its own, and the decay time that was asked for.
use super::common::*;

const SECONDS: usize = 3;

/// Left and right response to one mono click at frame zero.
fn impulse_response(params: &[(&str, f64)]) -> [Vec<f32>; 2] {
    let mut click = vec![0.; RATE as usize * SECONDS];
    click[0] = 0.5;
    let mut reverb = configured("oxitone.reverb", params);
    render(reverb.as_mut(), &click, &click, 256)
}

fn frames(seconds: f64) -> usize {
    (seconds * RATE) as usize
}

fn energy(x: &[f32]) -> f64 {
    x.iter().map(|v| (*v as f64).powi(2)).sum()
}

/// Share of samples beyond one standard deviation in 20 ms, relative to noise (1.0).
/// A few separate echoes score near zero.
fn echo_density(x: &[f32], at: f64) -> f64 {
    let window = &x[frames(at)..frames(at + 0.02)];
    let deviation = rms(window);
    let outside = window.iter().filter(|v| v.abs() as f64 > deviation).count();
    outside as f64 / window.len() as f64 / 0.3173
}

fn correlation(a: &[f32], b: &[f32]) -> f64 {
    let dot: f64 = a.iter().zip(b).map(|(a, b)| *a as f64 * *b as f64).sum();
    dot / (energy(a) * energy(b)).sqrt()
}

#[test]
fn tail_is_dense_within_a_tenth_of_a_second() {
    let [left, right] = impulse_response(&[("predelayMs", 0.)]);
    for channel in [&left, &right] {
        assert!(rms(&channel[frames(0.004)..frames(0.03)]) > 1e-3);
        for at in [0.1, 0.2, 0.4] {
            let density = echo_density(channel, at);
            assert!(density > 0.6, "echo density {density} at {at} s");
        }
    }
}

#[test]
fn a_mono_source_leaves_two_unrelated_channels() {
    let [left, right] = impulse_response(&[("predelayMs", 0.)]);
    for (from, to) in [(0.0, 0.08), (0.08, 0.5), (0.5, 1.5)] {
        let range = frames(from)..frames(to);
        let c = correlation(&left[range.clone()], &right[range]);
        assert!(
            c.abs() < 0.25,
            "left/right correlation {c} in {from}..{to} s"
        );
    }
}

#[test]
fn a_source_on_one_side_is_first_heard_on_that_side() {
    let mut click = vec![0.; frames(1.0)];
    click[0] = 0.5;
    let silence = vec![0.; click.len()];
    let mut reverb = configured("oxitone.reverb", &[("predelayMs", 0.)]);
    let [left, right] = render(reverb.as_mut(), &click, &silence, 256);
    let early = 0..frames(0.03);
    assert!(energy(&left[early.clone()]) > 100. * energy(&right[early]));
    // After a few trips through the network the tail fills both sides.
    let late = frames(0.4)..frames(0.9);
    let balance = energy(&left[late.clone()]) / energy(&right[late]);
    assert!((0.5..2.0).contains(&balance), "late balance {balance}");
}

#[test]
fn tail_does_not_repeat_itself() {
    // A comb rings: its tail matches itself one loop later. Noise matches itself at no lag.
    let [left, _] = impulse_response(&[("predelayMs", 0.), ("damping", 0.)]);
    let tail = &left[frames(0.3)..frames(1.3)];
    let total = energy(tail);
    let mut strongest = (0, 0.0f64);
    for lag in frames(0.002)..frames(0.1) {
        let dot: f64 = tail[lag..]
            .iter()
            .zip(tail)
            .map(|(a, b)| *a as f64 * *b as f64)
            .sum();
        if (dot / total).abs() > strongest.1 {
            strongest = (lag, (dot / total).abs());
        }
    }
    assert!(
        strongest.1 < 0.12,
        "tail repeats after {} frames with correlation {}",
        strongest.0,
        strongest.1
    );
}

#[test]
fn low_frequencies_decay_in_the_requested_time_and_damping_shortens_the_highs() {
    for seconds in [0.8, 2.0] {
        let decay_of = |hz: f64, damping: f64| {
            let mut burst = sine(hz, 0.5, frames(0.1));
            burst.resize(frames(SECONDS as f64), 0.);
            let mut reverb = configured(
                "oxitone.reverb",
                &[
                    ("decaySeconds", seconds),
                    ("damping", damping),
                    ("predelayMs", 0.),
                ],
            );
            let [left, _] = render(reverb.as_mut(), &burst, &burst, 256);
            // Level drop between two windows a quarter of the decay time apart, scaled to 60 dB.
            let step = seconds / 4.;
            let first = rms(&left[frames(0.25)..frames(0.25 + step)]);
            let second = rms(&left[frames(0.25 + step)..frames(0.25 + 2. * step)]);
            step * 60. / (20. * (first / second).log10())
        };
        let low = decay_of(250., 0.4);
        assert!(
            (low / seconds - 1.).abs() < 0.2,
            "{seconds} s asked, {low} s at 250 Hz"
        );
        let open = decay_of(6000., 0.);
        assert!(
            open > seconds * 0.7,
            "{seconds} s asked, {open} s at 6 kHz undamped"
        );
        let damped = decay_of(6000., 0.6);
        assert!(
            damped < open * 0.6,
            "damping left {damped} s of {open} s at 6 kHz"
        );
    }
}

#[test]
fn every_sample_rate_stays_stable_at_the_longest_decay() {
    for rate in [22_050., 44_100., 96_000., 192_000.] {
        let mut reverb = configured("oxitone.reverb", &[("decaySeconds", 12.), ("damping", 0.)]);
        reverb.prepare(rate, 256);
        set(reverb.as_mut(), &[("decaySeconds", 12.), ("damping", 0.)]);
        let noise: Vec<f32> = (0..rate as usize)
            .map(|n| ((n * 7919 % 2003) as f32 / 1001.5 - 1.) * 0.5)
            .collect();
        let mut input = noise.clone();
        input.resize(rate as usize * 4, 0.);
        let [left, right] = render(reverb.as_mut(), &input, &input, 256);
        let second = rate as usize;
        for channel in [&left, &right] {
            assert!(channel.iter().all(|v| v.is_finite()));
            assert!(rms(&channel[3 * second..]) < rms(&channel[second..2 * second]));
        }
    }
}
