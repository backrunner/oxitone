use super::{key_at, sharp};

#[test]
fn every_root_is_selectable_including_black_notes_and_the_highest_g() {
    let mut white = 0.;
    for key in 0..=127 {
        let black = sharp(key);
        let x = if black { white } else { white + 0.5 };
        assert_eq!(key_at(x / 75., 0.3), key);
        if !black {
            assert_eq!(key_at(x / 75., 0.8), key);
            white += 1.;
        }
    }
    assert_eq!(white, 75.);
    assert_eq!(key_at(1., 1.), 127);
}
