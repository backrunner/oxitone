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

pub fn header_source(this: &PluginWindow) -> Option<&'static str> {
    if !this.single_page() || !this.plots.iter().any(|p| p.waveform.is_some()) {
        return None;
    }
    match this.details.as_ref()?.info.descriptor.plugin_id.as_str() {
        "oxitone.sampler" => Some("sample"),
        "oxitone.slicer" => Some("state.sampleId"),
        _ => None,
    }
}

pub fn source(this: &PluginWindow, key: &str, cx: &mut Context<PluginWindow>) -> Stateful<Div> {
    let (waveform, label) = super::sample_strip::content(this, key);
    let body = div()
        .when(waveform, |d| d.w_full())
        .max_w_full()
        .my_1()
        .px_3()
        .py_1()
        .text_size(px(font::CAPTION))
        .child(label);
    super::sample_target::target(body, key, this, cx)
}

pub fn view(this: &PluginWindow, cx: &mut Context<PluginWindow>) -> Div {
    let t = this.panel_theme();
    let bank = this.sample_bank();
    let row = if header_source(this).is_some() {
        div()
    } else if let Some(bank) = bank {
        super::sample_bank::view(this, bank, cx)
    } else {
        let keys = slot_keys(this);
        if keys.is_empty() {
            return div();
        }
        let mut row = div().flex().flex_wrap().gap_1().px_3();
        for key in &keys {
            row = row.child(source(this, key, cx));
        }
        row
    };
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
        let title = bank
            .and_then(|m| m.slots.iter().find(|s| s.key == active_slot))
            .map(|slot| slot.describe())
            .unwrap_or_else(|| format!("Assign audio resource to '{display_slot}'"));
        picker = picker.child(
            div()
                .text_size(px(font::CAPTION))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(t.text))
                .child(title),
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
                    .child("Drop an audio file from the Browser to assign a sample."),
            );
        } else {
            let mut list = div().flex().flex_wrap().gap_1();
            for (idx, (label, source)) in items.into_iter().enumerate() {
                let slot_for_click = active_slot.clone();
                let recorded = this.parameter_bounds.clone();
                list = list.child(
                    t.ghost(format!("assign-res-{idx}"), label)
                        .when(idx == 0, |d| {
                            d.relative().child(
                                canvas(
                                    move |at, _, _| {
                                        recorded.borrow_mut().insert("first-sample".into(), at);
                                    },
                                    |_, _, _, _| {},
                                )
                                .absolute()
                                .inset_0()
                                .size_full(),
                            )
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            assign_resource(this, slot_for_click.clone(), source.clone(), cx);
                        })),
                );
            }
            picker = picker.child(
                div()
                    .id("available-samples")
                    .w_full()
                    .max_h(px(118.))
                    .overflow_y_scroll()
                    .child(list),
            );
        }
        wrapper = wrapper.child(picker);
    }
    wrapper
}
