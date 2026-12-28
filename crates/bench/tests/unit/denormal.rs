use super::denormal_tail;
use oxitone_dsp::ftz::{flush_denormal, FtzGuard};

#[test]
fn decay_contains_both_normal_and_nonzero_subnormal_words() {
    for len in [0, 1, 2, 3, 255, 256, 4096] {
        let tail = denormal_tail(len);
        assert_eq!(tail.len(), len);
        if len == 0 {
            continue;
        }
        let bits: Vec<_> = tail.iter().map(|x| x.to_bits()).collect();
        assert_eq!(bits[0], 1f32.to_bits());
        assert!(bits.windows(2).all(|p| p[0] >= p[1]));
        let (normal, tiny) = bits.split_at(len.div_ceil(2));
        assert!(normal.iter().all(|&x| x >= f32::MIN_POSITIVE.to_bits()));
        assert!(tiny
            .iter()
            .all(|&x| (1..f32::MIN_POSITIVE.to_bits()).contains(&x)));
        if len > 1 {
            assert_eq!(bits[len - 1], 1);
        }
    }
}

#[test]
fn realtime_mode_keeps_the_fixture_until_the_flush_operation() {
    let _guard = FtzGuard::new();
    let input = denormal_tail(4096);
    let mut flushed = 0;
    for value in input {
        assert_ne!(value.to_bits(), 0);
        let output = flush_denormal(value);
        if output.to_bits() == 0 {
            flushed += 1;
        } else {
            assert_eq!(value.to_bits(), output.to_bits());
        }
    }
    assert_eq!(flushed, 2048);
}
