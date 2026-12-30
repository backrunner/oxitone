use super::*;

#[test]
fn arming_uses_vendor_ids_and_allows_disarming_at_the_limit() {
    let mut selected = Selection::default();
    for id in (0..PARAMETER_LIMIT as u32).rev() {
        selected.toggle(id);
    }
    assert_eq!(selected.parameters.len(), PARAMETER_LIMIT);
    assert!(!selected.can_toggle(4095));
    selected.toggle(4095);
    assert!(!selected.parameters.contains(&4095));
    assert!(selected.can_toggle(0));
    selected.toggle(0);
    assert!(selected.can_toggle(4095));
    selected.toggle(4095);
    assert_eq!(selected.parameters.len(), PARAMETER_LIMIT);
    assert_eq!(selected.parameters.last(), Some(&4095));
}
