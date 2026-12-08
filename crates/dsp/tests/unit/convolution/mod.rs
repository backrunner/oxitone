use super::*;

#[test]
fn partitioned_matches_direct_convolution_across_multiple_partitions_and_reset() {
    let impulse: Vec<_> = (0..777)
        .map(|i| ((i as f64 * 0.83).sin() * (-0.01 * i as f64).exp()) as f32)
        .collect();
    let input: Vec<_> = (0..923)
        .map(|i| (i as f64 * 0.21).sin() as f32 * 0.2)
        .collect();
    let mut engine = PartitionedConvolver::new(&impulse);
    let mut expected = vec![0f64; input.len() + impulse.len() + PART];
    for (i, x) in input.iter().enumerate() {
        for (j, h) in impulse.iter().enumerate() {
            expected[i + j + PART] += *x as f64 * *h as f64;
        }
    }
    for _ in 0..2 {
        for (i, reference) in expected.iter().enumerate() {
            let y = engine.next(input.get(i).copied().unwrap_or(0.));
            assert!(
                (y as f64 - reference).abs() < 2e-6,
                "{i}: {y} != {reference}"
            );
        }
        engine.reset();
    }
}
