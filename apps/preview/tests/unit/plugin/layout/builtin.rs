use crate::plugin::{catalog::LibraryInfo, plot::tests::details};

#[test]
fn descriptor_groups_keep_first_seen_order_and_literal_ids() {
    let mut d = details(oxitone_instruments::wavetable::descriptor().clone());
    d.info.library = Some(LibraryInfo {
        path: "vendor".into(),
        sha256: "0".repeat(64),
        display_name: None,
    });
    let descriptor = std::sync::Arc::make_mut(&mut d.info.descriptor);
    let ids = ["z.band.level", "attack", "a.freq", "z.band.mix", "release"];
    descriptor.parameters.truncate(ids.len());
    for (p, id) in descriptor.parameters.iter_mut().zip(ids) {
        p.id = id.into();
    }
    let layout = super::panel(&d);
    let groups = &layout.pages[0].groups;
    assert_eq!(
        groups.iter().map(|g| g.id.as_str()).collect::<Vec<_>>(),
        ["z.band", "Controls", "a"]
    );
    let bindings = |index: usize| {
        groups[index]
            .controls
            .iter()
            .flat_map(|c| c.bindings())
            .collect::<Vec<_>>()
    };
    assert_eq!(bindings(0), ["z.band.level", "z.band.mix"]);
    assert_eq!(bindings(1), ["attack", "release"]);
    assert_eq!(bindings(2), ["a.freq"]);
}
