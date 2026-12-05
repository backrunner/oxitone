//! Opt-in README/code framing of the real workspace; only view preferences change.
use crate::{app::preview::Preview, workspace::layout::DockMode};
use gpui::*;

pub fn prepare(view: &mut Preview, cx: &mut Context<Preview>) {
    let layout = std::env::var("OXITONE_PREVIEW_CAPTURE_LAYOUT").unwrap_or_default();
    if layout == "status" {
        view.status_details = true;
        cx.notify();
        return;
    }
    if layout != "readme" && layout != "code" {
        return;
    }
    // `code` frames the README workspace with the code editor docked beside it.
    view.document.show_code = layout == "code";
    let pattern = view.project.as_ref().and_then(|project| {
        crate::pattern::navigation::patterns(project)
            .get(1)
            .map(|pattern| pattern.id.clone())
    });
    if let Some(pattern) = pattern {
        view.select_pattern(&pattern);
    }
    view.document.patterns_open = false;
    view.workspace.dock_open = true;
    view.workspace.dock = DockMode::Split;
    view.workspace.editor_height = 430.;
    cx.notify();
}
