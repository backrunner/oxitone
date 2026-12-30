use super::{Frequency, Params, Scale, SpectrogramState, Theme};
use crate::visualizer::fft::FftScratch;
use std::{collections::BTreeMap, sync::Arc};

#[test]
fn hover_reuses_a_frame_and_only_new_columns_or_scale_changes_replace_it() {
    let theme = Theme::from_appearance(gpui::WindowAppearance::Dark);
    let mut state = SpectrogramState::default();
    let mut fft = FftScratch::default();
    let p = Params::Map(None);
    let push = |s: &mut SpectrogramState, fft: &mut FftScratch, n: usize| {
        s.push(&vec![0.25; n * 2], 48000., fft, &p);
    };
    let freq = Frequency::new(48000., 3.);
    let scale = Scale::new(&p, theme);
    let frame = |s: &SpectrogramState| s.texture.frame(s, &scale, freq);
    push(&mut state, &mut fft, 1920);
    let first = frame(&state);
    push(&mut state, &mut fft, 500);
    assert!(Arc::ptr_eq(&frame(&state), &first));
    push(&mut state, &mut fft, 1420);
    let next = frame(&state);
    assert!(!Arc::ptr_eq(&next, &first));
    assert!(Arc::ptr_eq(&next, &frame(&state)));
    for (parameter, value) in [("palette", 1.), ("floorDb", -70.)] {
        let map = BTreeMap::from([(parameter.into(), value)]);
        let adjusted = Scale::new(&Params::Map(Some(&map)), theme);
        let before = frame(&state);
        let after = state.texture.frame(&state, &adjusted, freq);
        assert!(!Arc::ptr_eq(&before, &after));
        assert!(Arc::ptr_eq(
            &after,
            &state.texture.frame(&state, &adjusted, freq)
        ));
    }
    let tilted = state
        .texture
        .frame(&state, &scale, Frequency::new(48000., 0.));
    assert!(!Arc::ptr_eq(&tilted, &frame(&state)));
}
