//! Explicit resource drop targets and interactive resource picker wizard for
//! Sampler, Slicer, Convolver, and ABI v2 resource-declaring plugins.
use crate::browser::sample_drop::{SampleDestination, SampleDrop, SampleSource};
use crate::document::wire::DocumentOperation;
use crate::plugin::details::DetailTarget;
use crate::plugin::panel::window::PluginWindow;
use crate::ui::tokens::font;
use gpui::{prelude::*, *};
use std::path::Path;

fn slot_keys(this: &PluginWindow) -> Vec<String> {
    let Some(details) = &this.details else {
        return Vec::new();
    };
    let id = details.info.descriptor.plugin_id.as_str();
    let mut keys: Vec<String> = match id {
        "oxitone.sampler" => vec!["sample".into()],
        "oxitone.slicer" => vec!["state.sampleId".into()],
        "oxitone.convolver" => vec!["impulse".into()],
        _ if id.starts_with("vst3.") => Vec::new(),
        _ => details
            .info
            .descriptor
            .resources
            .iter()
            .map(|r| r.id.clone())
            .collect(),
    };
    if !id.starts_with("vst3.") {
        for (key, _) in &details.resources {
            if !keys.contains(key) {
                keys.push(key.clone());
            }
        }
    }
    keys
}

fn bound_label(this: &PluginWindow, key: &str) -> Option<String> {
    let details = this.details.as_ref()?;
    let sample_id = if key == "state.sampleId" {
        details
            .state
            .as_ref()
            .and_then(|s| s.get("sampleId"))
            .and_then(|v| v.as_str())
    } else {
        details
            .resources
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, id)| id.as_str())
    }?;
    let uri = this
        .project
        .snapshot
        .samples
        .iter()
        .find(|s| s.id == sample_id)
        .map(|s| s.asset_uri.as_str())
        .unwrap_or(sample_id);
    Some(
        Path::new(uri)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(uri)
            .to_owned(),
    )
}

fn assign_resource(
    this: &mut PluginWindow,
    resource: String,
    source: SampleSource,
    cx: &mut Context<PluginWindow>,
) {
    let target = this.target.clone();
    let identity = this.identity.clone();
    let _ = this.owner.update(cx, |preview, cx| {
        let Some(order) = preview
            .document
            .view
            .as_ref()
            .and_then(|v| v.arrangement_order.as_ref())
        else {
            return;
        };
        let Some(project) = preview.project.as_ref() else {
            return;
        };
        let Some(resolved) = crate::plugin::identity::follow(project, &target, &identity) else {
            return;
        };
        let bus = matches!(resolved, DetailTarget::BusInsert(..));
        let owners = if bus {
            &order.mixer_channels
        } else {
            &order.channels
        };
        let Some(index) = owners.iter().position(|id| id == resolved.owner()) else {
            return;
        };
        preview.document_request(DocumentOperation::SampleDrop {
            drop: SampleDrop {
                source,
                destination: SampleDestination::Plugin {
                    owner: if bus { "bus" } else { "channel" }.into(),
                    index,
                    slot: resolved.slot(),
                    resource,
                },
            },
        });
        cx.notify();
    });
    this.resource_picker = None;
    cx.notify();
}

pub fn view(this: &PluginWindow, cx: &mut Context<PluginWindow>) -> Div {
    this.sample_slots.borrow_mut().clear();
    let keys = slot_keys(this);
    if keys.is_empty() {
        return div();
    }
    let t = this.theme;
    let mut row = div().flex().flex_wrap().gap_1().px_3();
    for key in &keys {
        let bounds = this.sample_slots.clone();
        let canvas_key = key.clone();
        let click_key = key.clone();
        let open = this.resource_picker.as_deref() == Some(key.as_str());
        let display_slot = if key == "state.sampleId" {
            "sample"
        } else {
            key.as_str()
        };
        let label = match bound_label(this, key) {
            Some(name) => format!("{display_slot}: {name} · Choose"),
            None => format!("↓ Assign or drop audio · {display_slot}"),
        };
        row = row.child(
            div()
                .id(SharedString::from(format!("sample-slot-{key}")))
                .relative()
                .my_1()
                .px_3()
                .py_1()
                .rounded_md()
                .cursor_pointer()
                .bg(rgb(if open { t.raised } else { t.panel }))
                .border_1()
                .border_color(rgb(if open { t.accent } else { t.border }))
                .text_size(px(font::CAPTION))
                .text_color(rgb(if open { t.text } else { t.muted }))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.resource_picker.as_deref() == Some(click_key.as_str()) {
                        this.resource_picker = None;
                    } else {
                        this.resource_picker = Some(click_key.clone());
                    }
                    cx.notify();
                }))
                .child(
                    canvas(
                        move |area, _, _| {
                            bounds.borrow_mut().insert(canvas_key.clone(), area);
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full(),
                ),
        );
    }

    let mut wrapper = div().flex().flex_col().child(row);
    if let Some(active_slot) = this.resource_picker.clone() {
        let mut picker = div()
            .mx_3()
            .mb_2()
            .p_2()
            .rounded_md()
            .bg(rgb(t.raised))
            .border_1()
            .border_color(rgb(t.border))
            .flex()
            .flex_col()
            .gap_1();
        let display_slot = if active_slot == "state.sampleId" {
            "sample"
        } else {
            active_slot.as_str()
        };
        picker = picker.child(
            div()
                .text_size(px(font::CAPTION))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(t.text))
                .child(format!("Assign audio resource to '{display_slot}'")),
        );

        let mut items: Vec<(String, SampleSource)> = Vec::new();
        if let Some(owner) = this.owner.upgrade() {
            let preview = owner.read(cx);
            if let Some(order) = preview
                .document
                .view
                .as_ref()
                .and_then(|v| v.arrangement_order.as_ref())
            {
                for (index, sample_id) in order.samples.iter().enumerate() {
                    let name = this
                        .project
                        .snapshot
                        .samples
                        .iter()
                        .find(|s| &s.id == sample_id)
                        .map(|s| {
                            Path::new(&s.asset_uri)
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or(&s.asset_uri)
                                .to_owned()
                        })
                        .unwrap_or_else(|| sample_id.clone());
                    items.push((format!("Project · {name}"), SampleSource::Project { index }));
                }
            }
            for entries in preview.document.browser.children.values().flatten() {
                for entry in entries {
                    if !entry.directory && items.len() < 48 {
                        let name = entry
                            .path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("audio");
                        items.push((
                            format!("File · {name}"),
                            SampleSource::File {
                                path: entry.path.display().to_string(),
                            },
                        ));
                    }
                }
            }
        }
        if items.is_empty() {
            picker = picker.child(
                div()
                    .text_size(px(font::CAPTION))
                    .text_color(rgb(t.muted))
                    .child(
                    "No project samples loaded yet — drop an audio file from the Browser sidebar.",
                ),
            );
        } else {
            let mut list = div().flex().flex_wrap().gap_1();
            for (idx, (label, source)) in items.into_iter().enumerate() {
                let slot_for_click = active_slot.clone();
                list = list.child(t.ghost(format!("assign-res-{idx}"), label).on_click(
                    cx.listener(move |this, _, _, cx| {
                        assign_resource(this, slot_for_click.clone(), source.clone(), cx);
                    }),
                ));
            }
            picker = picker.child(list);
        }
        wrapper = wrapper.child(picker);
    }
    wrapper
}
