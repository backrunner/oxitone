use super::{amplitudes, N};

#[test]
fn source_partials_measure_a_closed_cycle_ignore_dc_and_reject_the_endpoint() {
    let mut values: Vec<_> = (0..N)
        .map(|i| {
            let a = std::f32::consts::TAU * i as f32 / N as f32;
            0.25 + (2. * a + 0.19).sin() * 0.6 + (32. * a).cos() * 0.13
        })
        .collect();
    values.push(999.);
    for (i, v) in amplitudes(&values).iter().enumerate() {
        let expected = match i + 1 {
            2 => 0.6,
            32 => 0.13,
            _ => 0.,
        };
        assert!((*v - expected).abs() < 0.00001);
    }
}
