use super::{caption, first_with_groups, section_index};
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
    assert_eq!((matched, groups), (41, 112));
}
