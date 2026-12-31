use crate::ui::tokens::font;
use crate::{plugin::library::manager::CatalogEntry, ui::theme::Theme};
use gpui::{prelude::*, *};

pub fn information(theme: Theme, entry: &CatalogEntry) -> Div {
    let mut info = div().flex().flex_col().gap_2();
    let package = entry.package_name.as_ref().map(|name| {
        entry
            .package_version
            .as_ref()
            .map_or_else(|| name.clone(), |version| format!("{name}@{version}"))
    });
    let source_label = match entry.source.as_str() {
        "oxp-project" => Some("Project OXP".into()),
        "oxp-global" => Some("Global OXP".into()),
        "builtin" => Some("Built-in".into()),
        "package" => Some("Package".into()),
        "vst3" => Some("VST3".into()),
        _ => Some(entry.source.clone()),
    };
    for (label, value) in [
        ("Version", Some(entry.plugin_version.clone())),
        ("Oxitone", entry.host_range.clone()),
        (
            "Registry",
            entry.registry_status.as_ref().map(|status| status.label()),
        ),
        ("Vendor", Some(entry.vendor.clone())),
        ("Identifier", Some(entry.plugin_id.clone())),
        ("Source", source_label),
        ("Validation", Some(entry.validation.clone())),
        ("Package", package),
        ("OXP package", entry.oxp_path.clone()),
        ("OXP format", entry.oxp_format.clone()),
        ("License", entry.license.clone()),
        ("Library", entry.library_path.clone()),
        ("SHA-256", entry.sha256.clone()),
        (
            "VST3 bundle",
            entry.vst3.as_ref().map(|v| v.bundle_path.clone()),
        ),
        (
            "VST3 class",
            entry.vst3.as_ref().map(|v| v.class_id.clone()),
        ),
        (
            "Use",
            entry.vst3.as_ref().map(|_| "Offline WAV rendering".into()),
        ),
    ] {
        let Some(value) = value.filter(|v| !v.is_empty()) else {
            continue;
        };
        info = info.child(
            div()
                .flex()
                .gap_3()
                .text_size(px(font::SMALL))
                .child(
                    div()
                        .w(px(80.))
                        .flex_shrink_0()
                        .text_color(rgb(theme.muted))
                        .child(label),
                )
                .child(div().flex_1().min_w_0().child(value)),
        );
    }
    info
}
