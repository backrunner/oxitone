use super::*;

#[test]
fn bipolar_and_unipolar_scales_agree_with_the_cap() {
    let center = point(px(124.), px(200.));
    let at = |fraction| polar(center, sweep(fraction), 10.);
    let left = at(0.);
    let right = at(1.);
    assert!(left.x < center.x && left.y > center.y);
    assert!(right.x > center.x && right.y > center.y);
    assert!((left.y - right.y).abs() < px(0.0001));
    assert_eq!(at(0.5), point(center.x, center.y - px(10.)));

    for (from, to) in [(0., 1.), (0.5, 0.), (0.5, 1.), (0.501, 0.498)] {
        assert!(band(center, 10., 2.5, from, to).is_some());
    }
    assert!(band(center, 10., 2.5, 0.5, 0.5).is_none());
}

#[test]
fn curves_follow_the_ring_in_both_directions() {
    let center = point(px(316.5), px(112.75));
    for (a, b) in [(0_f32, 1_f32), (1., 0.), (0.5, 0.12), (0.5, 0.987)] {
        let segments = ((b - a).abs() * 9.).ceil() as usize;
        let mut start = polar(center, sweep(a), 41.);
        for (end, control) in edge(center, 41., sweep(a), sweep(b), segments) {
            for i in 0..=16 {
                let t = i as f32 / 16.;
                let u = 1. - t;
                let p = start * (u * u) + control * (2. * t * u) + end * (t * t);
                let d = p - center;
                let r = f32::from(d.x).hypot(f32::from(d.y));
                assert!((r - 41.).abs() <= 0.025, "radius {r}");
            }
            start = end;
        }
        let delta = start - polar(center, sweep(b), 41.);
        assert!(delta.x.abs() < px(0.0001) && delta.y.abs() < px(0.0001));
    }
}

#[test]
#[ignore = "release GPUI path construction benchmark"]
fn benchmark_dial_tracks() {
    use crate::plugin::controls::dial::LARGE;
    use std::{hint::black_box, time::Instant};

    for (kind, radius, width, origin) in [
        ("mixer", 10., 2.5, 0.5),
        ("regular", 23., 3.1, 0.),
        ("large", 23. * LARGE, 3.1 * LARGE, 0.),
    ] {
        let mut times = Vec::with_capacity(1000);
        for round in 0..1050 {
            let start = Instant::now();
            for i in 0..32 {
                let center = black_box(point(
                    px(17. + (i % 8) as f32 * 76.),
                    px(33. + (i / 8) as f32 * 93.),
                ));
                let value = black_box(i as f32 / 31.);
                black_box(band(center, radius, width, 0., 1.).unwrap());
                if value != origin {
                    black_box(band(center, radius, width, origin, value).unwrap());
                }
            }
            if round >= 50 {
                times.push(start.elapsed().as_nanos());
            }
        }
        times.sort_unstable();
        eprintln!(
            "Dial tracks {}",
            serde_json::json!({
                "kind": kind, "dials": 32, "warmups": 50, "samples": times.len(),
                "p50Ns": times[499], "p95Ns": times[949], "p99Ns": times[989]
            })
        );
    }
}
