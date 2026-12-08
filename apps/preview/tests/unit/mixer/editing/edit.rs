use super::{adjust, Control};
#[test]
fn fader_has_silence_unity_and_six_db_ceiling() {
    assert_eq!(adjust(Control::Level, 1., -130.), 0.);
    assert!((adjust(Control::Level, 0., 60. / 66. * 130.) - 1.).abs() < 1e-9);
    assert!((adjust(Control::Level, 1., 130.) - 2.).abs() < 1e-9);
    assert_eq!(adjust(Control::Pan, 0., 250.), 1.);
}
