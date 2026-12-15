use super::{Headroom, UNITY_SUM, WINDOW};

#[test]
fn fixed_point_running_sum_exhibits_zero_drift_and_returns_to_exact_unity() {
    let mut hr = Headroom::new(48_000.0);
    let mut rng = 0xA5A5_5A5A_F0F0_0F0Fu64;
    for i in 0..2_000_000 {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        // Alternate chaotic multi-voice overload spikes with quiet passages.
        let peak = if (i / 2048) % 3 == 0 {
            0.2 + ((rng >> 40) as f32 / ((1u32 << 24) as f32)) * 2.4
        } else {
            0.1
        };
        let g = hr.next(peak);
        assert!(g.is_finite() && g > 0.0 && g <= 1.0);
    }

    // Running sum must always match the exact integer sum of the ring buffer.
    let exact_ring_sum: u64 = hr.history.iter().copied().sum();
    assert_eq!(hr.sum, exact_ring_sum);
    assert_eq!(hr.history.len(), WINDOW);

    // Let hold + exponential release settle back to unity.
    let mut last = 0.0_f32;
    for _ in 0..192_000 {
        last = hr.next(0.0);
    }
    assert_eq!(hr.sum, UNITY_SUM);
    assert_eq!(last, 1.0_f32);
}
