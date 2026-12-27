//! Bundled front panels and compact descriptor fallback for external plugins.

use crate::{
    plugin::details::PluginDetails,
    plugin::layout::model::{knob, Control, Group, Layout, Page, PanelSize},
};
use oxitone_core::wire::ParameterUnit;

pub fn panel(details: &PluginDetails) -> Layout {
    let descriptor = &details.info.descriptor;
    let bundled = details.info.library.is_none();
    let pages = if descriptor.plugin_id == "oxitone.wavetable"
        && descriptor.plugin_version == "1.0.0"
        && bundled
    {
        crate::plugin::layout::synth::pages()
    } else if descriptor.plugin_id == "oxitone.additive"
        && descriptor.plugin_version == "1.0.0"
        && bundled
    {
        super::additive::pages()
    } else if descriptor.plugin_id == "oxitone.noise"
        && descriptor.plugin_version == "1.0.0"
        && bundled
    {
        super::noise::pages()
    } else if descriptor.plugin_id == "oxitone.drumkit"
        && descriptor.plugin_version == "1.0.0"
        && bundled
    {
        super::drumkit::pages()
    } else if let Some(pages) = bundled
        .then(|| crate::plugin::layout::effect::pages(descriptor))
        .flatten()
    {
        pages
    } else if let Some(pages) = bundled
        .then(|| crate::visualizer::pages(descriptor))
        .flatten()
    {
        pages
    } else if let Some(pages) = bundled
        .then(|| crate::plugin::controls::builtin::sampler_pages(descriptor))
        .flatten()
    {
        pages
    } else {
        let mut groups: Vec<Group> = Vec::new();
        for spec in &descriptor.parameters {
            let group = spec
                .id
                .rsplit_once('.')
                .map_or("Controls", |(group, _)| group);
            // A descriptor's label is authoritative, including external dotted IDs.
            let label = spec.label.as_str();
            if !groups.iter().any(|g| g.id == group) {
                groups.push(Group {
                    id: group.into(),
                    title: crate::plugin::group_names::title(group),
                    columns: 4,
                    controls: vec![],
                });
            }
            let control = if spec.unit == ParameterUnit::Enum && spec.min == 0. && spec.max == 1. {
                Control::Toggle {
                    parameter: spec.id.clone(),
                    label: Some(label.into()),
                }
            } else if spec.unit == ParameterUnit::Enum {
                Control::Readout {
                    parameter: spec.id.clone(),
                    label: Some(label.into()),
                }
            } else {
                knob(&spec.id, label)
            };
            groups
                .iter_mut()
                .find(|g| g.id == group)
                .unwrap()
                .controls
                .push(control);
        }
        for group in &mut groups {
            group.columns = (group.controls.len() as u32).clamp(1, 4);
        }
        vec![Page {
            id: "main".into(),
            title: "Controls".into(),
            groups,
        }]
    };
    let count = descriptor.parameters.len();
    let wide =
        pages.iter().any(|page| page.groups.len() > 1) || descriptor.plugin_id == "oxitone.limiter";
    let mut layout = Layout {
        ui_version: "1.0".into(),
        plugin_id: descriptor.plugin_id.clone(),
        plugin_version: descriptor.plugin_version.clone(),
        title: details.name.clone(),
        size: if bundled
            && descriptor.plugin_version == "1.0.0"
            && descriptor.plugin_id == "oxitone.wavetable"
        {
            PanelSize {
                width: 1120,
                height: 650,
            }
        } else if bundled
            && crate::visualizer::is_visualizer(&descriptor.plugin_id)
            && descriptor.plugin_version == "1.0.0"
        {
            PanelSize {
                width: 920,
                height: 660,
            }
        } else if bundled
            && matches!(
                descriptor.plugin_id.as_str(),
                "oxitone.eq"
                    | "oxitone.dynamic-eq"
                    | "oxitone.multiband-transient"
                    | "oxitone.drumkit"
            )
            && descriptor.plugin_version == "1.0.0"
        {
            PanelSize {
                width: 1120,
                height: match descriptor.plugin_id.as_str() {
                    "oxitone.eq" => 592,
                    "oxitone.dynamic-eq" => 752,
                    _ => 740,
                },
            }
        } else if bundled && descriptor.plugin_version == "1.0.0" && pages[0].groups.len() == 3 {
            let simple = pages[0].groups.iter().all(|g| g.controls.len() <= 5);
            PanelSize {
                width: 1120,
                height: match descriptor.plugin_id.as_str() {
                    "oxitone.tape" => 582,
                    "oxitone.sampler" => 664,
                    "oxitone.multisampler" => 624,
                    _ if simple => 612,
                    _ => 740,
                },
            }
        } else {
            PanelSize {
                width: if !bundled {
                    700
                } else if matches!(
                    descriptor.plugin_id.as_str(),
                    "oxitone.warmth" | "oxitone.maximizer"
                ) {
                    // Two diagrams and the valves or needle meter share one row.
                    1120
                } else if count > 8 {
                    840
                } else if count > 4 || wide {
                    760
                } else {
                    640
                },
                height: if bundled {
                    if descriptor.plugin_id == "oxitone.convolver" {
                        660
                    } else if descriptor.plugin_id == "oxitone.spectral-balancer" {
                        692
                    } else if pages.iter().any(|page| page.groups.len() > 2) {
                        748
                    } else if pages.len() == 1
                        && pages[0]
                            .groups
                            .iter()
                            .all(|g| g.controls.len() <= g.columns as usize)
                    {
                        576
                    } else {
                        640
                    }
                } else {
                    500
                },
            }
        },
        pages,
    };
    // Every bundled 1.0 device has room for its nameplate and display bezels.
    if bundled && descriptor.plugin_version == "1.0.0" {
        layout.size.width = layout.size.width.max(760);
        let device = crate::plugin::appearance::Device::for_plugin(
            &descriptor.plugin_id,
            &descriptor.plugin_version,
            true,
        );
        let extras = crate::plugin::panel::sizing::extras(&layout, device);
        layout.size.height += (crate::plugin::panel::fit::CASE + extras) as u32;
    }
    layout
}
