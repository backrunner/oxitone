//! Panel content; navigation is pinned above the scroll region.
use crate::plugin::panel::window::PluginWindow;
use gpui::{prelude::*, *};

pub fn view(this: &PluginWindow, width: f32, cx: &mut Context<PluginWindow>) -> Div {
    let theme = this.theme;
    let Some(layout) = &this.panel else {
        return div();
    };
    let Some(details) = &this.details else {
        return div();
    };
    let mut content = div().w_full().p_3().flex().flex_col().gap_2();
    if details.info.descriptor.plugin_id.starts_with("vst3.") {
        content = content.child(crate::plugin::controls::vst3::view(this, cx));
        content = content.child(crate::plugin::controls::vst3_recording::view(this, cx));
    }
    let key = (
        details.info.descriptor.plugin_id.clone(),
        details.info.descriptor.plugin_version.clone(),
    );
    if let Some(error) = this.project.panels.error(&key) {
        let fallback = if this.project.panels.layouts.contains_key(&key) {
            "Showing the last valid layout"
        } else {
            "Showing the default layout"
        };
        content = content.child(theme.notice(
            crate::ui::notice::Tone::Warning,
            "Custom panel layout was rejected",
            &format!("{error}\n{fallback}"),
            4,
            &[],
        ));
    }
    let Some(page) = layout
        .pages
        .iter()
        .find(|p| p.id == this.page)
        .or(layout.pages.first())
    else {
        return content;
    };
    if !this.project.panels.layouts.contains_key(&key) {
        if crate::visualizer::is_visualizer(&details.info.descriptor.plugin_id) {
            content = content.child(crate::visualizer::panel_view(this, width, cx));
        } else if !this.plots.is_empty() {
            content = content.child(crate::plugin::plot::view::view(this, width, cx));
        }
    }
    content
        .child(crate::plugin::panel::groups::view(
            this,
            &page.groups,
            width,
            cx,
        ))
        .when(details.parameters.is_empty(), |d| {
            d.child(theme.label("No parameter controls"))
        })
}
