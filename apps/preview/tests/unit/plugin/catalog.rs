use super::{display_name, Catalog, LibraryInfo, PluginInfo};
use std::sync::Arc;

fn catalog(entries: &[(&str, &str)]) -> Catalog {
    entries
        .iter()
        .map(|(id, version)| {
            let mut descriptor = oxitone_instruments::wavetable::descriptor().clone();
            descriptor.plugin_id = (*id).into();
            descriptor.plugin_version = (*version).into();
            let info = PluginInfo {
                descriptor: Arc::new(descriptor),
                library: Some(LibraryInfo {
                    path: "pad.oxp".into(),
                    sha256: "0".repeat(64),
                    display_name: Some("Pad".into()),
                }),
                instances: Default::default(),
            };
            (((*id).into(), (*version).into()), info)
        })
        .collect()
}

#[test]
fn slots_name_the_version_once_a_project_mixes_them() {
    let one = catalog(&[("acme.pad", "1.0.0"), ("acme.padding", "2.0.0")]);
    assert_eq!(display_name(&one, "acme.pad", "1.0.0"), "Pad");
    let two = catalog(&[("acme.pad", "1.0.0"), ("acme.pad", "2.0.0")]);
    assert_eq!(display_name(&two, "acme.pad", "1.0.0"), "Pad 1.0.0");
    assert_eq!(display_name(&two, "acme.pad", "2.0.0"), "Pad 2.0.0");
}
