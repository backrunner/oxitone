use super::{Display, Mode, Params, RgbaImage, VectorscopeState};
use std::sync::Arc;

const DISPLAY: Display = Display {
    mode: Mode::Lissajous,
    gain: 1.,
    persistence: 0.6,
    color: 0x6bf0c6,
    radius: 240,
};
const SIZE: u32 = DISPLAY.radius * 2 + 1;

fn alpha(image: &RgbaImage, x: u32, y: u32) -> u8 {
    image.get_pixel(x, y)[3]
}

#[test]
fn default_and_compact_panels_light_only_sampled_positions_and_brighten_repeats() {
    for (width, height) in [(920., 724.), (440., 540.)] {
        let display = Display::new(&Params::Map(None), DISPLAY.color, width, height);
        assert!(display.mode == Mode::Lissajous);
        let mut state = VectorscopeState::new(48_000);
        let mut pairs = Vec::new();
        for mid in -9..=9 {
            for side in -3..=3 {
                if mid != 0 || side != 0 {
                    pairs.extend([(mid + side) as f32 / 16., (mid - side) as f32 / 16.]);
                }
            }
        }
        state.push(&pairs);
        let first = display.bitmap(&state);
        let center = display.radius;
        assert_eq!(alpha(&first, center, center), 0);
        assert_eq!(first.pixels().filter(|p| p[3] > 0).count(), pairs.len() / 2);
        state.push(&pairs);
        let brighter = display.bitmap(&state);
        for (a, b) in first.pixels().zip(brighter.pixels()) {
            if a[3] == 0 {
                assert_eq!(b[3], 0);
            } else {
                assert!(b[3] > a[3] && b[2] > a[2]);
            }
        }
    }
}

#[test]
fn quarter_rate_quadrature_keeps_all_four_positions_without_connecting_them() {
    // At 48 kHz a 1600-frame read used to take every fourth pair, aliasing a
    // 12 kHz quadrature signal to a single position.
    let mut state = VectorscopeState::new(48_000);
    state.push(&[1., 0., 0., 1., -1., 0., 0., -1.].repeat(400));
    let quarter = (SIZE - 1) / 4;
    let mid = quarter * 2;
    let image = DISPLAY.bitmap(&state);
    for x in [quarter, 3 * quarter] {
        for y in [quarter, 3 * quarter] {
            assert!(alpha(&image, x, y) > 240);
            assert_eq!(alpha(&image, x, mid), 0);
            assert_eq!(alpha(&image, mid, y), 0);
        }
    }
    let xy = Display {
        mode: Mode::Xy,
        ..DISPLAY
    }
    .bitmap(&state);
    for edge in [0, SIZE - 1] {
        assert!(alpha(&xy, mid, edge) > 240);
        assert!(alpha(&xy, edge, mid) > 240);
    }
    // The diamond sides would pass through these points.
    assert_eq!(alpha(&xy, quarter, quarter), 0);
    assert_eq!(alpha(&xy, 3 * quarter, quarter), 0);
}

#[test]
fn a_single_off_stride_transient_fades_without_a_line_back_to_silence() {
    let mut input = vec![0.; 3200];
    input[2] = 1.;
    let mut state = VectorscopeState::new(48_000);
    state.push(&input);
    let quarter = (SIZE - 1) / 4;
    let first = DISPLAY.bitmap(&state);
    assert!(alpha(&first, quarter, quarter) > 0);
    assert_eq!(first.pixels().filter(|p| p[3] > 0).count(), 1);
    state.push(&input[4..]);
    let faded = DISPLAY.bitmap(&state);
    assert!(alpha(&faded, quarter, quarter) < alpha(&first, quarter, quarter));
    state.push(&[0.; 16_384]);
    assert!(DISPLAY.bitmap(&state).pixels().all(|p| p[3] == 0));
}

#[test]
fn identical_pcm_produces_identical_pixels_at_different_refresh_rates() {
    let input: Vec<_> = (0..16000)
        .flat_map(|i| {
            let phase = i as f32 * 0.1;
            [phase.sin(), phase.cos()]
        })
        .collect();
    let mut whole = VectorscopeState::new(48_000);
    let mut split = VectorscopeState::new(48_000);
    whole.push(&input);
    for chunk in input.chunks(222) {
        split.push(chunk);
    }
    for mode in [Mode::Lissajous, Mode::Xy] {
        let display = Display { mode, ..DISPLAY };
        let image = display.bitmap(&whole);
        assert_eq!(image, display.bitmap(&split));
        let mid = (SIZE - 1) as f32 / 2.;
        let radius = match mode {
            Mode::Lissajous => mid * std::f32::consts::FRAC_1_SQRT_2,
            Mode::Xy => mid,
        };
        let mut hits = 0;
        for (x, y, pixel) in image.enumerate_pixels() {
            if pixel[3] != 0 {
                hits += 1;
                let distance = (x as f32 - mid).hypot(y as f32 - mid);
                assert!((distance - radius).abs() < 0.71);
            }
        }
        assert!(hits as f32 > radius * 5.);
    }
}

#[test]
fn redraw_reuses_the_texture_until_samples_or_display_settings_change() {
    let mut state = VectorscopeState::new(48_000);
    state.push(&[0.5, 0.5]);
    let frame = |s: &VectorscopeState, display| s.texture.frame(s, display);
    let initial = frame(&state, DISPLAY);
    assert!(Arc::ptr_eq(&initial, &frame(&state, DISPLAY)));
    state.push(&[0.5, -0.5]);
    assert!(!Arc::ptr_eq(&initial, &frame(&state, DISPLAY)));
    for change in [
        Display {
            gain: 2.,
            ..DISPLAY
        },
        Display {
            persistence: 0.,
            ..DISPLAY
        },
        Display {
            mode: Mode::Xy,
            ..DISPLAY
        },
        Display {
            color: 0x112233,
            ..DISPLAY
        },
        Display {
            radius: 128,
            ..DISPLAY
        },
    ] {
        let before = frame(&state, DISPLAY);
        let after = frame(&state, change);
        assert!(!Arc::ptr_eq(&before, &after));
        assert!(Arc::ptr_eq(&after, &frame(&state, change)));
    }
}
