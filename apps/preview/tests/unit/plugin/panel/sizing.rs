use super::*;
use crate::plugin::layout::model::{knob, Group, Page, PanelSize};

fn layout(groups: &[usize]) -> Layout {
    Layout {
        ui_version: "1.0".into(),
        plugin_id: "oxitone.test".into(),
        plugin_version: "1.0.0".into(),
        title: "Test".into(),
        size: PanelSize {
            width: 760,
            height: 600,
        },
        pages: vec![Page {
            id: "main".into(),
            title: "Controls".into(),
            groups: groups
                .iter()
                .map(|count| Group {
                    id: "group".into(),
                    title: "Group".into(),
                    columns: 4,
                    controls: (0..*count).map(|i| knob(&format!("p{i}"), "P")).collect(),
                })
                .collect(),
        }],
    }
}

#[test]
fn only_a_single_short_row_gets_large_dials() {
    assert!(few_dials(&layout(&[3])));
    assert!(few_dials(&layout(&[3, 2])));
    assert!(!few_dials(&layout(&[3, 3])));
    assert!(!few_dials(&layout(&[1, 1, 1])));
    assert!(!few_dials(&layout(&[0])));
}

#[test]
fn instruments_reserve_a_keybed_and_analyzers_reserve_nothing() {
    assert_eq!(extras(&layout(&[8]), Device::Wave), KEYBED);
    assert_eq!(extras(&layout(&[3]), Device::Sample), KEYBED + HERO);
    assert_eq!(extras(&layout(&[3]), Device::Drive), HERO);
    assert_eq!(extras(&layout(&[3]), Device::Monitor), 0.);
}
