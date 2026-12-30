use super::*;

#[test]
fn laptop_window_fits_three_oscillators_without_truncating_names_for_a_second_icon() {
    let panel = Oscillators::new(952., 558.);
    assert!(panel.three_across);
    assert!(!panel.inline_wave);
    assert_eq!(panel.canvas + FIXED_HEIGHT, 558.);
    assert!(panel.canvas > 100.);
    assert!(!Oscillators::new(939., 558.).three_across);
    assert!(Oscillators::new(1118., 641.).inline_wave);
}

#[test]
fn miniatures_yield_to_bank_and_wave_names_in_narrow_columns() {
    for width in [318., 338., 375., 720., 799., 940., 1099.] {
        assert!(!Oscillators::new(width, 515.).inline_wave);
    }
    for width in [376., 560., 719., 800., 939., 1100.] {
        assert!(Oscillators::new(width, 515.).inline_wave);
    }
}

#[test]
fn chooser_fits_nine_tiles_in_exactly_the_waveform_slot_at_every_height() {
    for height in 330..760 {
        let panel = Oscillators::new(952., height as f32);
        assert!((34.0..=58.).contains(&panel.tile));
        assert!(3. * panel.tile + PICKER_CHROME <= panel.display());
        assert!((110.0..=224.).contains(&panel.canvas));
    }
    let compact = Oscillators::new(438., 503.);
    assert!(!compact.three_across && compact.inline_wave);
    assert_eq!(compact.canvas, 110.);
    assert_eq!(compact.tile, 34.);
    for (width, height) in [(438., 677.), (1118., 677.)] {
        let panel = Oscillators::new(width, height);
        assert_eq!(panel.display(), 274.);
        assert_eq!(panel.tile, 58.);
    }
}
