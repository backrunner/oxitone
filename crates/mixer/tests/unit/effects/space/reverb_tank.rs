use super::*;
use crate::effects::space::reverb::{damping_target, decay_profile};

#[test]
fn display_model_matches_all_tank_poles_and_nominal_reference_frequencies() {
    for rate in [8000., 44_100., 48_000., 96_000., 192_000.] {
        let mut tank = Tank::new(rate);
        for damping in [0., 0.03, 0.4, 0.75, 1.] {
            let decay = 2.4;
            tank.set_decay(decay, damping);
            for (i, (length, pole)) in damping_lines(rate, damping).into_iter().enumerate() {
                assert_eq!(tank.damping[i], pole as f32);
                assert_eq!(tank.lengths[i] / rate, length);
            }
            let curve = decay_profile(decay, damping, rate);
            let (hz, target) = damping_target(decay, damping, rate);
            assert!((curve(0.) - decay).abs() < 1e-8);
            assert!((curve(hz) - target).abs() < 1e-6);
            assert!(curve(hz * 0.5) >= curve(hz));
            assert!(curve(hz) >= curve(rate * 0.49));
            assert!(curve(rate * 0.49) > 0.);
        }
    }
}
