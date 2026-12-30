use super::{fits_half, in_pairs, pin, Control, Page};
use crate::plugin::layout::model::{group, knob};

fn page() -> Page {
    Page {
        id: "motion".into(),
        title: "Motion".into(),
        groups: vec![
            group(
                "amp",
                "Amplifier",
                4,
                vec![Control::Envelope {
                    label: None,
                    attack: "attack".into(),
                    decay: "decay".into(),
                    sustain: "sustain".into(),
                    release: "release".into(),
                }],
            ),
            group("tuning", "Pitch motion", 3, vec![knob("sweep", "Sweep")]),
        ],
    }
}

#[test]
fn compact_graph_tabs_leave_the_author_layout_and_binding_order_intact() {
    let mut page = page();
    assert!(pin(&page, 410., 510.));
    assert!(!pin(&page, 760., 390.));
    assert!(!pin(&page, 410., 810.));
    assert!(in_pairs(&page, 760.));
    assert!(fits_half(&page.groups[0], 760.));
    assert_eq!(
        page.groups[0].controls[0].bindings(),
        ["attack", "decay", "sustain", "release"]
    );
    page.groups[1].title = "Long custom group title with no short form".into();
    assert!(!pin(&page, 410., 510.));
    page.groups.truncate(1);
    assert!(!pin(&page, 410., 510.));
}

#[test]
fn avoid_compressing_wide_mixer_rows_or_detaching_two_small_groups() {
    let mut page = page();
    page.groups[0] = group("mixer", "Mixer", 5, vec![knob("voice", "Voice")]);
    assert!(!pin(&page, 410., 510.));
    assert!(!in_pairs(&page, 760.));
    assert!(!fits_half(&page.groups[0], 760.));
    page.groups
        .push(group("noise", "Noise", 2, vec![knob("noise", "Noise")]));
    assert!(in_pairs(&page, 760.));
    assert!(fits_half(&page.groups[1], 760.));
    assert!(fits_half(&page.groups[2], 760.));
}
