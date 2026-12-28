use super::read_ring_lagrange3;

#[test]
fn ring_retains_the_neighbor_weight_just_past_integer_delay() {
    let mut ring = [0.; 257];
    let d = 2.0f64.powi(-28);
    let weight = (d * (d + 1.) * (2. - d) * 0.5) as f32;
    for pos in [0, 1, 2, 3, 64, 256] {
        let impulse = (pos + ring.len() - 3) % ring.len();
        ring[impulse] = 1.;
        assert_eq!(read_ring_lagrange3(&ring, ring.len(), pos, 2. + d), weight);
        ring[impulse] = 0.;
    }
}

#[test]
fn linear_tap_keeps_quiet_fraction_even_with_a_long_line() {
    let mut ring = vec![0.; 24 * 192_000];
    let d = 2.0f64.powi(-34);
    ring[0] = 1.;
    assert_eq!(read_ring_lagrange3(&ring, ring.len(), 2, 1. + d), d as f32);
}

#[cfg(feature = "effects-full")]
#[test]
fn fractional_tap_retains_the_neighbor_weight_before_integer_delay() {
    let mut line = super::FractionalDelay::new(8);
    line.push(1.);
    line.push(0.);
    let d = 2.0f64.powi(-28);
    assert_eq!(line.read(3. - d), (d * (d + 1.) * (2. - d) * 0.5) as f32);
    let x = f32::MAX * 0.75;
    line.push(-x);
    line.push(x);
    assert_eq!(line.read(1.5), 0.);
}

#[test]
fn wrapped_taps_reproduce_a_cubic_at_fractional_delays() {
    // The recorded sequence is a polynomial in the distance to the write
    // head, so no interpolation implementation is needed as a reference.
    let cubic = |x: f64| 3. * x.powi(3) - 11. * x.powi(2) + 17. * x - 5.;
    let mut ring = [0.; 67];
    for pos in 0..ring.len() {
        for ago in 1..=ring.len() {
            ring[(pos + ring.len() - ago) % ring.len()] = cubic(ago as f64) as f32;
        }
        for delay in [2., 2.125, 2.43, 3.93, 5.75, 37.121, 63.375, 64.] {
            let actual = read_ring_lagrange3(&ring, ring.len(), pos, delay);
            assert_eq!(actual, cubic(delay) as f32, "pos={pos} delay={delay}");
        }
    }
}
