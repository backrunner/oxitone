//! Resolve the editor and synchronization status from the last accepted source.
use crate::{app::preview::Preview, engine::model::ViewProject, plugin::details::PluginDetails};
use std::sync::Arc;

pub(crate) fn resolve_panel(
    project: &ViewProject,
    details: Option<&PluginDetails>,
) -> Option<Arc<crate::plugin::layout::model::Layout>> {
    let details = details?;
    let descriptor = &details.info.descriptor;
    Some(
        project
            .panels
            .layouts
            .get(&(
                descriptor.plugin_id.clone(),
                descriptor.plugin_version.clone(),
            ))
            .cloned()
            .unwrap_or_else(|| Arc::new(crate::plugin::layout::builtin::panel(details))),
    )
}
pub(crate) fn sync_status(owner: &Preview) -> String {
    if let Some(error) = owner.active_diagnostic() {
        format!("Last good · {}", error.code)
    } else if owner.status == "Building code"
        || owner
            .document
            .view
            .as_ref()
            .is_some_and(|v| v.status == "building")
    {
        "Building · Last good".into()
    } else {
        "Synced".into()
    }
}
