use super::{caption, first_with_groups, pinned_page, section_index};
use crate::plugin::{layout::builtin::panel, plot::tests::details};

#[test]
fn compact_pages_keep_every_control_addressable_and_other_pages_intact() {
    let descriptors = oxitone_mixer::builtin_effect_plugins()
        .iter()
        .map(|p| p.descriptor().clone())
        .chain(
            oxitone_instruments::builtin_plugins()
                .iter()
                .map(|p| p.descriptor().clone()),
        )
        .collect::<Vec<_>>();
    let mut matched = 0;
    let mut groups = 0;
    for descriptor in descriptors {
        let layout = panel(&details(descriptor));
        if layout.plugin_id == "oxitone.saturator" {
            let [group] = layout.pages[0].groups.as_slice() else {
                panic!("curve and oversampling must remain visible together")
            };
            assert_eq!(
                group
                    .controls
                    .iter()
                    .flat_map(|c| c.bindings())
                    .collect::<Vec<_>>(),
                ["driveDb", "curve", "oversample", "outputDb"]
            );
            assert!(layout.size.height <= 560);
        }
        for (index, page) in layout.pages.iter().enumerate() {
            let selected = first_with_groups(&layout, &page.id);
            assert_eq!(selected.is_some(), index == 0 && page.groups.len() > 1);
            let Some(page) = selected else { continue };
            matched += 1;
            groups += page.groups.len();
            let mut names = std::collections::HashSet::new();
            for (i, group) in page.groups.iter().enumerate() {
                let label = caption(&group.title);
                assert!(!label.is_empty() && names.insert(label));
                assert!(!group.controls.is_empty());
                for parameter in group.controls.iter().flat_map(|c| c.bindings()) {
                    assert_eq!(
                        section_index(page, parameter),
                        Some(i),
                        "{} {parameter}",
                        layout.plugin_id
                    );
                }
            }
            if matches!(
                layout.plugin_id.as_str(),
                "oxitone.eq" | "oxitone.dynamic-eq"
            ) {
                for i in 1..=4 {
                    assert_eq!(section_index(page, &format!("band{i}.freqHz")), Some(i - 1));
                }
            } else if layout.plugin_id == "oxitone.noise" {
                assert_eq!(section_index(page, "filter.cutoff"), Some(1));
            } else if layout.plugin_id == "oxitone.tape" {
                assert_eq!(section_index(page, "wow"), Some(2));
            }
            assert_eq!(section_index(page, "unknown"), None);
        }
    }
    // Signal monitors have separate descriptors checked in the native capture suite.
    assert_eq!((matched, groups), (39, 108));
}

#[test]
fn instrument_subpages_switch_between_complete_racks_and_pinned_groups() {
    let mut counts = vec![];
    for descriptor in oxitone_instruments::builtin_plugins()
        .iter()
        .map(|p| p.descriptor().clone())
    {
        let layout = panel(&details(descriptor));
        for page in layout.pages.iter().skip(1) {
            let pinned = pinned_page(&layout, &page.id, 438., 490.);
            assert!(pinned_page(&layout, &page.id, 1120., 735.).is_none());
            if page.id == "matrix" {
                assert!(pinned.is_none());
                continue;
            }
            let groups = &pinned.unwrap().groups;
            let mut names = std::collections::HashSet::new();
            for group in groups {
                assert!(names.insert(caption(&group.title)));
            }
            counts.push(names.len());
            if page.id == "modulation" && layout.plugin_id == "oxitone.wavetable" {
                assert_eq!(groups[0].id, "amp");
                assert_eq!(section_index(page, "lfo2.phase"), Some(4));
            }
        }
    }
    counts.sort_unstable();
    assert_eq!(counts, [2, 2, 3, 3, 3, 5, 7]);
}

#[test]
fn medium_width_uses_tabs_for_wrapped_effects_but_keeps_the_oscillator_trio() {
    let effects = oxitone_mixer::builtin_effect_plugins();
    for plugin in [
        "oxitone.tape",
        "oxitone.delay",
        "oxitone.compressor",
        "oxitone.balance",
    ] {
        let d = effects
            .iter()
            .map(|p| p.descriptor())
            .find(|d| d.plugin_id == plugin)
            .unwrap();
        let layout = panel(&details(d.clone()));
        let page = &layout.pages[0].id;
        assert_eq!(
            pinned_page(&layout, page, 958., 605.).unwrap().groups.len(),
            3
        );
        assert!(pinned_page(&layout, page, 1000., 605.).is_none());
        assert!(pinned_page(&layout, page, 958., 1020.).is_none());
    }
    let layout = panel(&details(
        oxitone_instruments::wavetable::descriptor().clone(),
    ));
    assert!(pinned_page(&layout, "sound", 958., 605.).is_none());
    assert!(pinned_page(&layout, "sound", 938., 605.).is_some());
}
