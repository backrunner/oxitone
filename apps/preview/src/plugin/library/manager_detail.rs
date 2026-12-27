//! On-demand maintenance, separate from browsing and instance parameters.
use crate::ui::tokens::font;
use crate::{
    app::preview::Preview,
    document::wire::DocumentOperation,
    plugin::library::manager::{CatalogEntry, LibrarySection},
};
use gpui::{prelude::*, *};

impl Preview {
    pub(crate) fn plugin_catalog_detail(
        &self,
        entry: &CatalogEntry,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = self.theme;
        let window = self
            .document
            .windows
            .bounds(crate::workspace::windows::manager::WindowId::Plugins)
            .height;
        // The selected card stays fully visible above the drawer, even in the smallest window.
        let height = (window * 0.35).min(window - 224.).clamp(72., 190.);
        let frame = div()
            .h(px(height))
            .flex_shrink_0()
            .flex()
            .border_t_1()
            .border_color(rgb(t.border));
        let mut panel = div()
            .id("plugin-catalog-detail")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&self.document.manager.details_scroll)
            .px_3()
            .py_2()
            .flex()
            .flex_col()
            .gap_2();
        let scrollbar = crate::ui::scrollbar::view(
            "plugin-catalog-detail-scrollbar",
            crate::workspace::state::Axis::Vertical,
            &self.document.manager.details_scroll,
            self,
            cx,
        );
        if self.document.manager.section == Some(LibrarySection::Uses) {
            return frame
                .child(
                    panel.child(crate::plugin::usage_list::view(self, entry, cx).flex_shrink_0()),
                )
                .child(scrollbar);
        }
        if let Some(error) = &entry.diagnostic {
            panel = panel.child(
                div()
                    .flex_shrink_0()
                    .text_size(px(font::SMALL))
                    .text_color(rgb(t.danger))
                    .child(error.clone()),
            );
        }
        let mut actions = div().flex_shrink_0().flex().flex_wrap().gap_1();
        let mut operations = Vec::new();
        if entry.source != "builtin" && entry.availability == "available" {
            operations.push((
                if entry.source == "vst3" {
                    "Inspect"
                } else {
                    "Verify"
                },
                DocumentOperation::VerifyPlugin {
                    plugin: entry.handle.clone(),
                },
            ));
        }
        if let Some(package) = &entry.package_name {
            if entry.availability != "available" {
                operations.push((
                    "Install",
                    DocumentOperation::InstallPlugin {
                        package_name: package.clone(),
                        version: None,
                    },
                ));
            }
            operations.push((
                "Repair",
                DocumentOperation::RepairPlugin {
                    package_name: package.clone(),
                },
            ));
            operations.push((
                "Update",
                DocumentOperation::UpgradePlugin {
                    package_name: package.clone(),
                    version: None,
                },
            ));
            operations.push((
                "Uninstall",
                DocumentOperation::UninstallPlugin {
                    package_name: package.clone(),
                },
            ));
        }
        for (label, operation) in operations {
            let enabled = self.document_operation_ready(&operation);
            actions = actions.child(
                t.ghost(format!("plugin-action-{label}"), label)
                    .opacity(if enabled { 1. } else { 0.4 })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.document_request(operation.clone());
                        cx.notify();
                    })),
            );
        }
        frame
            .child(
                panel.child(actions).child(
                    crate::plugin::library::manager_info::information(t, entry).flex_shrink_0(),
                ),
            )
            .child(scrollbar)
    }
}
