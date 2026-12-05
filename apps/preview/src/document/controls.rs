//! Pattern edit scope and source inspector; requests are routed by DocumentUi.
use crate::{app::preview::Preview, document::wire::DocumentOperation};
use gpui::{prelude::*, *};
impl Preview {
    pub fn pattern_controls(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                theme
                    .ghost(
                        "source-scope",
                        if self.composite_selected() {
                            "Pattern part"
                        } else if self.document.edit_shared {
                            "Shared definition"
                        } else {
                            "This clip"
                        },
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.composite_selected() {
                            this.document.edit_shared = !this.document.edit_shared;
                        }
                        this.document.notes.clear();
                        this.document.gesture = None;
                        cx.notify();
                    })),
            )
            .child(
                theme
                    .ghost("source-detach", "Detach…")
                    .opacity(if self.document_ready() && self.pattern_site().is_some() {
                        1.
                    } else {
                        0.4
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(site) = this.pattern_site() {
                            this.document_request(DocumentOperation::PlanMaterialize {
                                site: site.handle.clone(),
                                placement: this.edit_placement(),
                                edits: vec![],
                            });
                            cx.notify();
                        }
                    })),
            )
    }
}
