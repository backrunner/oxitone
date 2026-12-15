use super::*;
fn details() -> PluginDetails {
    crate::plugin::plot::tests::details(oxitone_instruments::wavetable::descriptor().clone())
}
fn set(d: &mut PluginDetails, id: &str, v: f64) {
    d.parameters
        .iter_mut()
        .find(|p| p.spec.id == id)
        .unwrap()
        .value = v;
}
#[test]
fn mode_changes_only_reveal_relevant_controls_without_changing_values() {
    let mut d = details();
    assert!(active(&d, "oscA.wavetable"));
    set(&mut d, "oscA.bank", 2.);
    assert!(!active(&d, "oscA.wavetable"));
    assert!(!active(&d, "oscA.morphTo"));
    assert!(active(&d, "oscA.position"));
    assert!(!active(&d, "oscA.warp"));
    set(&mut d, "oscA.warpMode", 1.);
    assert!(active(&d, "oscA.warp"));
    assert!(!active(&d, "oscA.detune"));
    set(&mut d, "oscA.unison", 4.);
    assert!(active(&d, "oscA.detune"));
    assert!(active(&d, "oscA.spread"));
    assert_eq!(value(&d, "oscA.detune"), 8.);
}
#[test]
fn custom_frames_and_drawn_curves_keep_their_own_controls() {
    let mut d = details();
    d.state = Some(serde_json::json!({"version":1,"oversampling":1,"oscC":[vec![0.;32]]}));
    assert!(!active(&d, "oscC.wavetable"));
    assert!(active(&d, "oscC.position"));
    assert!(!active(&d, "filter2.cutoff"));
    set(&mut d, "filter2.routing", 3.);
    assert!(active(&d, "filter2.cutoff"));
    set(&mut d, "lfo4.count", 5.);
    assert!(active(&d, "lfo4.point5"));
    assert!(!active(&d, "lfo4.point6"));
    set(&mut d, "mod.15.source", 14.);
    assert!(group_visible(&d, "route15"));
}

#[test]
fn routing_keeps_active_slots_and_one_empty_slot_accessible() {
    let mut d = details();
    assert!(group_visible(&d, "route0"));
    assert!(!group_visible(&d, "route1"));
    assert!(!active(&d, "mod.0.target"));
    set(&mut d, "mod.0.source", 1.);
    set(&mut d, "mod.6.source", 3.);
    assert!(active(&d, "mod.0.target"));
    assert!(group_visible(&d, "route1"));
    assert!(!group_visible(&d, "route2"));
    assert!(group_visible(&d, "route6"));
}
