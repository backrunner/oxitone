use super::{actions, Action};

#[test]
fn instrument_source_only_opens_or_replaces() {
    assert_eq!(actions(None, false), [Action::Open, Action::Replace]);
    assert!(actions(Some(0), false).contains(&Action::Remove));
    assert!(actions(Some(0), false).contains(&Action::Bypass));
}

#[test]
fn mix_knob_menu_offers_reset_and_automation() {
    let mix = actions(Some(0), true);
    assert_eq!(mix[0], Action::ResetMix);
    assert!(mix.contains(&Action::Automate) && !mix.contains(&Action::Remove));
}
