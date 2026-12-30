use super::{visibility, Control, FAMILIES};

#[test]
fn every_source_can_start_a_route_and_both_depths_stay_on_screen() {
    let matrix = crate::plugin::layout::synth::pages().pop().unwrap();
    assert_eq!(matrix.groups.len(), 16);
    let mut picks: Vec<_> = FAMILIES
        .iter()
        .flat_map(|(_, ids)| ids.iter().copied())
        .collect();
    picks.sort_unstable();
    for (i, group) in matrix.groups.iter().enumerate() {
        let [Control::Choice {
            parameter, options, ..
        }, Control::Choice { .. }, depth, curve] = group.controls.as_slice()
        else {
            panic!("unexpected route layout")
        };
        assert_eq!(parameter, &format!("mod.{i}.source"));
        assert_eq!(options[0].label, "Off");
        assert_eq!(picks, (1..options.len()).collect::<Vec<_>>());
        for &id in &picks {
            assert_eq!(options[id].value, id as f64);
        }
        for control in [depth, curve] {
            assert!(matches!(
                visibility::control(control).as_ref(),
                Control::Fader { .. }
            ));
        }
    }
}
