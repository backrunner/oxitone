use super::{adjust, Control};
#[test]
fn fader_has_silence_unity_and_six_db_ceiling() {
    for height in [80., 108., 160.] {
        let travel = f64::from(crate::mixer::meter::travel(height));
        assert_eq!(adjust(Control::Level, 1., -travel, travel), 0.);
        assert!((adjust(Control::Level, 0., 60. / 66. * travel, travel) - 1.).abs() < 1e-9);
        assert!((adjust(Control::Level, 1., travel, travel) - 2.).abs() < 1e-9);
        assert_eq!(adjust(Control::Pan, 0., 250., travel), 1.);
    }
}
