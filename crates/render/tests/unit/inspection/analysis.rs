use super::*;
use rustfft::FftPlanner;

#[test]
fn numeric_spectrum_preserves_levels_outside_the_figure_scale() {
    let mut spectrum = Spectrum::new(48_000, 256, 1, &mut FftPlanner::new());
    spectrum.grid[0][0..4].copy_from_slice(&[0., 1e-12, 0.5, 2.]);
    let json = serde_json::to_value(SpectrogramDbfs(&spectrum)).unwrap();
    assert_eq!(
        &json[0].as_array().unwrap()[..4],
        &[Value::Null, json!(-120.), json!(-3.), json!(3.)]
    );
}
