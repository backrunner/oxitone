use super::*;

#[test]
fn peak_and_rms_of_known_block() {
    let buf = [0.5f32, -0.5, 0.5, -0.5];
    assert_eq!(peak(&buf), 0.5);
    assert!((rms(&buf) - 0.5).abs() < 1e-7);
}

#[test]
fn accumulator_matches_single_shot() {
    let a = [0.25f32; 128];
    let b = [-0.75f32; 128];
    let mut m = Meter::new();
    m.add_block(&a);
    m.add_block(&b);
    let expect = (((0.25f64 * 0.25 + 0.75 * 0.75) / 2.0) as f32).sqrt();
    assert!((m.rms() - expect).abs() < 1e-6);
    assert_eq!(m.peak(), 0.75);
    assert_eq!(m.frames(), 256);
    m.reset();
    assert_eq!(m.rms(), 0.0);
}
