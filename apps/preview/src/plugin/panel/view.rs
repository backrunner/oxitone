//! Panel content; navigation is pinned above the scroll region.
use crate::plugin::panel::window::PluginWindow;
use gpui::{prelude::*, *};

pub fn view(this: &PluginWindow, width: f32, cx: &mut Context<PluginWindow>) -> Div {
    if this.parameter_list() {
        return crate::plugin::parameters::view(this, cx);
    }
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
        .when(!builtin, |d| d.gap_2())
        .when(this.lone_fader(), |d| d.min_h_full().justify_center());
    content = content.children(actions(this, cx));
    let key = (
        details.info.descriptor.plugin_id.clone(),
        details.info.descriptor.plugin_version.clone(),
    );
    let Some(page) = layout
        .pages
        .iter()
        .find(|p| p.id == this.page)
        .or(layout.pages.first())
    else {
        return content;
    };
    let groups = if !builtin {
        super::authored::view(this, page, width, cx)
    } else if this.device == crate::plugin::appearance::Device::Wave {
        super::synth_rack::view(this, page, width, cx)
    } else {
        super::groups::view(this, &page.groups, width, cx)
    };
    let mut diagrams = None;
    if !this.project.panels.layouts.contains_key(&key) {
        if crate::visualizer::is_visualizer(&details.info.descriptor.plugin_id) {
            diagrams = Some(crate::visualizer::panel_view(this, cx));
        } else if !this.plots.is_empty() && !(page.id == "modulation" && this.sections().is_some())
        {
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
        d.child(this.theme.label("No parameter controls"))
    })
}

/// Keep recovery notices and native actions accessible above either layout.
pub(crate) fn actions(this: &PluginWindow, cx: &mut Context<PluginWindow>) -> Option<Div> {
    let desc = &this.details.as_ref()?.info.descriptor;
    let key = (desc.plugin_id.clone(), desc.plugin_version.clone());
    let vst3 = desc.plugin_id.starts_with("vst3.");
    let error = this.project.panels.error(&key);
    if !vst3 && error.is_none() {
        return None;
    }
    let mut content = div().w_full().flex().flex_col().gap_1().p_2();
    if vst3 {
        content = content.child(crate::plugin::controls::vst3::view(this, cx));
        if this.recording.is_some() || this.recording_selection.expanded {
            content = content.child(crate::plugin::controls::vst3_recording::view(this, cx));
        }
    }
    if let Some(error) = error {
        let fallback = if this.project.panels.layouts.contains_key(&key) {
            "Showing the last valid layout"
        } else {
            "Showing the default layout"
        };
        content = content.child(this.theme.notice(
            crate::ui::notice::Tone::Warning,
            "Custom panel layout was rejected",
            &format!("{error}\n{fallback}"),
            4,
            &[],
        ));
    }
    Some(content)
}
