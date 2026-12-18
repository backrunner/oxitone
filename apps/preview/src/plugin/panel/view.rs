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
    let builtin = this.device != crate::plugin::appearance::Device::External;
    let mut content = div()
        .w_full()
        .flex()
        .flex_col()
        .when(!builtin, |d| d.p_3().gap_2());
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
    let groups = crate::plugin::panel::groups::view(this, &page.groups, width, cx);
    let mut diagrams = None;
    if !this.project.panels.layouts.contains_key(&key) {
        if crate::visualizer::is_visualizer(&details.info.descriptor.plugin_id) {
            diagrams = Some(crate::visualizer::panel_view(this, cx));
        } else if !this.plots.is_empty() {
            diagrams = Some(crate::plugin::plot::view::view(this, width, cx));
        }
    }
    // Stacked diagrams otherwise push all Sweep & Drift controls below the fold.
    let controls_first = width < 720. && key.0 == "oxitone.noise" && page.id == "motion";
    let content = content.when(diagrams.is_some(), |d| d.min_h_full());
    let groups = groups.flex_shrink_0();
    let content = if controls_first {
        content.child(groups).children(diagrams)
    } else {
        content.children(diagrams).child(groups)
    };
    content.when(details.parameters.is_empty(), |d| {
        d.child(theme.label("No parameter controls"))
    })
}
