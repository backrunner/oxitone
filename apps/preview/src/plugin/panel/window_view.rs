use crate::ui::tokens::font;
use crate::{
    plugin::panel::window::{DetailTab, PluginWindow},
    ui::theme::Theme,
};
use gpui::{prelude::*, *};

impl PluginWindow {
    /// Owner and slot. The name leads only where no nameplate shows it.
    pub fn title(&self) -> String {
        let Some(d) = &self.details else {
            return format!("{} — Not attached", self.target.label());
        };
        let place = d.target.slot().map_or_else(
            || d.owner_name.clone(),
            |slot| format!("{}, insert {}", d.owner_name, slot + 1),
        );
        if self.nameplate() || self.authored_title() == Some(d.name.as_str()) {
            place
        } else {
            format!("{} — {place}", d.name)
        }
    }
}

pub fn view(this: &PluginWindow, width: f32, cx: &mut Context<PluginWindow>) -> impl IntoElement {
    let theme = this.theme;
    let Some(details) = &this.details else {
        return div()
            .flex_1()
            .p_5()
            .child(theme.label("This slot is no longer attached"))
            .child(
                div()
                    .mt_3()
                    .text_size(px(font::TITLE))
                    .text_color(rgb(theme.muted))
                    .child(
                        "The window will update if this slot returns in a successful code build.",
                    ),
            );
    };
    let descriptor = &details.info.descriptor;
    let tabs = crate::plugin::panel::navigation::view(this, cx);
    let list = this.parameter_list();
    let host_below = this.authored_title().is_some();
    let mut content = div().w_full().flex().flex_col();
    match this.tab {
        DetailTab::Panel => {
            content = crate::plugin::panel::view::view(this, width, cx);
        }
        DetailTab::Parameters => content = crate::plugin::parameters::view(this, cx),
        DetailTab::Resources => content = crate::plugin::resources::view(this),
        DetailTab::Plugin => {
            content = content
                .p_4()
                .gap_2()
                .child(field(theme, "Plugin ID", descriptor.plugin_id.clone()))
                .child(field(theme, "Version", descriptor.plugin_version.clone()))
                .child(field(theme, "Type", format!("{:?}", descriptor.kind)))
                .child(field(
                    theme,
                    "Audio layout",
                    format!(
                        "{:?} → {:?}",
                        descriptor.input_layout, descriptor.output_layout
                    ),
                ))
                .child(field(
                    theme,
                    "Sidechain / Tail",
                    format!(
                        "{} / {}",
                        descriptor.capabilities.sidechain_input,
                        descriptor.capabilities.reports_tail
                    ),
                ))
                .child(field(
                    theme,
                    "Polyphony limit",
                    descriptor
                        .max_polyphony
                        .map_or_else(|| "Not declared".into(), |v| v.to_string()),
                ))
                .child(field(
                    theme,
                    "State schema",
                    descriptor
                        .state_schema
                        .as_ref()
                        .map_or_else(|| "None".into(), |v| v.as_str().into()),
                ))
                .child(field(
                    theme,
                    "Resource slots",
                    if descriptor.resources.is_empty() {
                        "None".into()
                    } else {
                        descriptor
                            .resources
                            .iter()
                            .map(|r| r.id.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    },
                ))
                .child(field(
                    theme,
                    "View",
                    if crate::visualizer::is_visualizer(&descriptor.plugin_id) {
                        "Native GPUI · Live insert tap (audio passthrough)"
                    } else {
                        "Native GPUI · Source values"
                    }
                    .into(),
                ));
            if let Some(library) = &details.info.library {
                content = content
                    .child(field(
                        theme,
                        "Source",
                        "Dynamic library · Audio ABI v2".into(),
                    ))
                    .child(field(theme, "Library", library.path.clone()))
                    .child(field(theme, "SHA-256", library.sha256.clone()));
            } else if descriptor.plugin_id.starts_with("vst3.") {
                content = content.child(field(theme, "Source", "VST3 · Isolated host".into()));
            } else {
                content = content.child(field(theme, "Source", "Built-in Rust plugin".into()));
            }
            for (label, value) in &details.settings {
                content = content.child(field(theme, label, value.clone()));
            }
        }
    }
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .relative()
        .text_color(rgb(this.panel_theme().text))
        .when(
            this.device == crate::plugin::appearance::Device::External
                && this.tab == DetailTab::Panel,
            |d| d.bg(rgb(theme.panel)),
        )
        .when_some(this.identity(), |d, skin| {
            d.bg(crate::plugin::skin::palette::finish(skin, theme.dark))
        })
        .when(this.sync_status != "Synced", |d| {
            d.child(
                div()
                    .px_4()
                    .py_1()
                    .text_size(px(font::CAPTION))
                    .text_color(rgb(theme.muted))
                    .child(this.sync_status.clone()),
            )
        })
        .when(!this.inline_host() && !host_below, |d| {
            d.child(crate::plugin::controls::host::view(this, cx))
        })
        .child(tabs)
        .when(!this.inline_host() && host_below, |d| {
            d.child(crate::plugin::controls::host::view(this, cx))
        })
        .when(!this.oscillator_page(), |d| {
            d.children(this.section_bar(cx))
        })
        .child(crate::plugin::controls::sample_slots::view(this, cx))
        .child(if list {
            content
        } else {
            div()
                .flex_1()
                .min_h_0()
                .relative()
                .flex()
                .child(
                    div()
                        .id("plugin-detail-scroll")
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .overflow_y_scroll()
                        .track_scroll(&this.scroll)
                        .child(content),
                )
                .child(crate::plugin::scroll::view(this, cx))
        })
        .children(super::keybed::view(this))
}

pub fn field(theme: Theme, label: &str, value: String) -> Div {
    div()
        .flex()
        .gap_3()
        .py_1()
        .border_b_1()
        .border_color(rgb(theme.border))
        .child(
            div()
                .w(px(118.))
                .flex_shrink_0()
                .text_size(px(font::SMALL))
                .text_color(rgb(theme.muted))
                .child(label.to_owned()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(font::SMALL))
                .child(value),
        )
}
