use super::{hz_max, Frequency};

#[test]
fn ticks_fit_above_and_below_cd_rates_and_track_the_grid() {
    for rate in [8_000., 16_000., 32_000., 44_100., 192_000.] {
        let f = Frequency::new(rate, 3.);
        for (width, vertical) in [(300., false), (728., false), (178., true), (376., true)] {
            let named: Vec<_> = f
                .ticks(width, vertical)
                .into_iter()
                .filter(|(_, s)| s.is_some())
                .collect();
            assert_eq!(named[0].0, 0.);
            assert_eq!(named.last().unwrap().0, 1.);
            assert!(named.windows(2).all(
                |ticks| (ticks[1].0 - ticks[0].0) * width > if vertical { 17.9 } else { 30.9 }
            ));
            assert_eq!(
                named.iter().any(|t| t.1.as_deref() == Some("20k")),
                rate > 41_000.
            );
        }
        assert!(f.position(5.).is_none() && f.position(21_000.).is_none());
        for hz in [20., 500., 1_000., hz_max(rate)] {
            assert!((f.hz(f.position(hz).unwrap()) - hz).abs() < 0.01);
        }
        assert_eq!(f.offset(1_000.), 0.);
        assert_eq!(f.offset(500.), -3.);
        assert_eq!(f.offset(2_000.), 3.);
    }
}
