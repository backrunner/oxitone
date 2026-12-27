use super::*;

#[test]
fn a_short_workspace_leaves_room_for_three_cards_and_preserves_external_bounds() {
    let panel = (1120., 740.);
    let desktop = (1060., 646.);
    let (w, h) = initial_size(panel, desktop, Device::Delay);
    assert!(w >= WIDE + 2.);
    assert!(w <= desktop.0 - 24. && h <= desktop.1 - 24.);
    assert!(((w - 2. - 56.) / 3. - 18.) >= 4. * 76.);
    assert_eq!(
        initial_size(panel, (1440., 860.), Device::Delay),
        (1120., 768.)
    );
    assert_eq!(
        initial_size(panel, desktop, Device::External),
        (desktop.0 * 0.9, desktop.1 * 0.92)
    );
    assert_eq!(initial_size(panel, (0., 0.), Device::Delay), (1120., 768.));
}

#[test]
fn dial_rows_keep_pairs_together_without_oversized_last_cells() {
    assert_eq!(columns(380., 6, true), 3);
    assert_eq!(columns(380., 5, true), 5);
    assert!(columns(976., 7, false) >= 7);
    assert_eq!(columns(72., 0, true), 1);
    assert_eq!(columns(0., 6, true), 1);
}

#[test]
fn dense_groups_use_the_available_width_and_height() {
    assert!(!pinned("oxitone.dynamic-eq", 1120., 743. + CASE));
    assert!(pinned("oxitone.dynamic-eq", 1034., 585.));
    assert!(pinned("oxitone.noise", 1034., 585.));
    assert!(!pinned("oxitone.eq", 1034., 585.));
    assert!(!pinned("oxitone.wavetable", 940., 585.));
    assert!(pinned("oxitone.wavetable", 939., 585.));
    assert!(!pinned("oxitone.isolator", 838., 739.));
}

#[test]
fn chart_height_respects_the_preferred_size_and_minimum_readable_plot() {
    assert_eq!(shrink(664., 656., 208., 128.), 208.);
    assert_eq!(shrink(664., 655., 208., 128.), 208.);
    assert_eq!(shrink(664., 585., 208., 128.), 138.);
    assert_eq!(shrink(664., 260., 208., 128.), 128.);
}
