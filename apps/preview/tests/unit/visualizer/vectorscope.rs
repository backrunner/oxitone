use super::{VectorscopeState, MAX_FRAMES};

#[test]
fn meters_are_calibrated_from_the_first_available_frames() {
    for (polarity, width) in [(1., 0.), (-1., 100.)] {
        let mut state = VectorscopeState::new(48_000);
        let samples: Vec<_> = (0..256)
            .flat_map(|i| {
                let s = (i as f32 * 0.1).sin();
                [s, polarity * s]
            })
            .collect();
        state.push(&samples);
        let m = state.meters().unwrap();
        assert_eq!(m.correlation, Some(polarity));
        assert_eq!(m.width_pct, width);
        assert_eq!(m.balance_db, 0.);
    }
}

#[test]
fn power_integration_is_independent_of_read_boundaries_and_block_level() {
    let mut state = VectorscopeState::new(48_000);
    let mut split = VectorscopeState::new(48_000);
    let mut input = [1., 1., -1., -1.].repeat(800);
    input.extend([0.1, -0.1, -0.1, 0.1].repeat(800));
    state.push(&input);
    for part in input.chunks(200) {
        split.push(part);
    }
    assert_eq!(state.meters(), split.meters());
    let m = state.meters().unwrap();
    assert!((m.correlation.unwrap() - 99. / 101.).abs() < 1e-6);
    assert!((m.width_pct - 100. / 101_f32.sqrt()).abs() < 1e-5);
    state.push(&[0.; 9598]);
    assert_eq!(state.meters().unwrap().correlation, Some(-1.));
    state.push(&[0., 0.]);
    assert!(state.meters().is_none());
}

#[test]
fn silent_channel_has_no_defined_correlation_and_balance_points_to_the_louder_side() {
    for (l, r, balance) in [(1., 0., -24.), (0., 1., 24.), (0.5, 1., 6.0206)] {
        let mut state = VectorscopeState::new(48_000);
        state.push(&[l, r, -l, -r]);
        let m = state.meters().unwrap();
        assert_eq!(m.correlation, (l * r != 0.).then_some(1.));
        assert!((m.balance_db - balance).abs() < 1e-4);
    }
}

#[test]
fn persistence_uses_audio_time_and_only_retains_the_bounded_tail() {
    for rate in [44_100, 48_000, 96_000, 192_000] {
        let mut state = VectorscopeState::new(rate);
        state.push(&[1., 0.].repeat(rate as usize / 2));
        state.push(&[0., 1., 0.25]);
        assert_eq!(state.trail(0.).count(), rate as usize / 30);
        assert_eq!(state.trail(1.).count(), 8 * rate as usize / 30);
        let mut trail = state.trail(0.);
        assert_eq!(trail.next(), Some(([0., 1.], 1.)));
        let (_, half) = trail.nth(rate as usize / 60 - 1).unwrap();
        assert!((half - 0.5).abs() < 1e-6);
    }
    let mut state = VectorscopeState::new(u32::MAX);
    state.push(&[1., 1.].repeat(MAX_FRAMES + 10));
    assert_eq!(state.pairs.len(), MAX_FRAMES);
}
