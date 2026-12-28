use super::Predelay;

#[test]
fn final_crossfade_sample_is_the_new_tap_even_when_quiet() {
    let mut delay = Predelay::new(48_000.);
    let before = [1., -0.5];
    let quiet = [2.0f32.powi(-40), -2.0f32.powi(-26)];
    assert_eq!(delay.next(before, 0), before);
    for _ in 0..delay.length - 2 {
        delay.next(before, 1);
    }
    delay.next(quiet, 1);
    assert_eq!(delay.next(before, 1), quiet);
}
