use super::{is_black, white_extent};

#[test]
fn white_keys_extend_under_neighbouring_black_keys() {
    // C (60) sits below C# and has B (59) beneath it: half a row above only.
    assert_eq!(white_extent(60, 100., 10.), (95., 110.));
    // D (62) is flanked by C# and D#.
    assert_eq!(white_extent(62, 100., 10.), (95., 115.));
    // E (64) has F above (white) and D# below.
    assert_eq!(white_extent(64, 100., 10.), (100., 115.));
    // G9 is the top key; F#9 sits beneath it.
    assert_eq!(white_extent(127, 0., 10.), (0., 15.));
    assert_eq!(white_extent(0, 0., 10.), (-5., 10.));
}

#[test]
fn twelve_tone_pattern_has_five_black_keys_per_octave() {
    assert_eq!((0..12).filter(|&p| is_black(p)).count(), 5);
    assert!(is_black(61) && !is_black(60) && !is_black(64) && !is_black(65));
}
