use super::DelayChannel;
use crate::effects::fractional::read_ring_lagrange3;

#[test]
fn resetting_an_echo_is_bitwise_equivalent_to_clearing_the_entire_line() {
    for len in [11, 16, 257] {
        let mut ring = DelayChannel::new(len);
        let mut eager = vec![0.; len];
        let mut rng = 987654321u32;
        for writes in [len * 3, 0, 1, len - 1, 3, len + 2, 2 * len + 9] {
            ring.reset();
            eager.fill(0.);
            assert_eq!(ring.pos, 0);
            assert_eq!(ring.written, 0);
            for i in 0..=writes {
                let pos = i % len;
                for delay in [
                    1.,
                    1.125,
                    1.999_999,
                    2.,
                    2.125,
                    2.75,
                    4.,
                    4.375,
                    len as f64 - 3.,
                    len as f64,
                    pos as f64 - 0.375,
                    pos as f64 + 0.375,
                    pos as f64 + 1.5,
                ] {
                    let want = read_ring_lagrange3(&eager, len, pos, delay);
                    assert_eq!(
                        ring.read(delay).to_bits(),
                        want.to_bits(),
                        "len={len} i={i} d={delay}"
                    );
                }
                if i < writes {
                    rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                    let value = rng as i32 as f32 / i32::MAX as f32;
                    ring.push(value);
                    eager[pos] = value;
                }
            }
        }
    }
}
