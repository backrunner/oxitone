//! Pattern edit scope and source inspector; requests are routed by DocumentUi.
use crate::{app::preview::Preview, document::wire::DocumentOperation, piano::toolbar::ToolLayout};
use gpui::{prelude::*, *};
impl Preview {
    pub fn pattern_controls(&self, layout: ToolLayout, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let compact = layout != ToolLayout::Full;
        if self.selected_clip.is_none() {
            return div().child(
                div()
                    .id("unplaced-pattern")
                    .text_size(px(crate::ui::tokens::font::CAPTION))
                    .text_color(rgb(theme.muted))
                    .child("Unplaced")
                    .tooltip(move |_, cx| {
                        crate::ui::controls::tip(
                            theme,
                            "Draw this pattern on a track to hear it",
                            cx,
                        )
                    }),
            );
        }
        let (label, short, detail) = if self.composite_selected() {
            (
                "Pattern part",
                "Part",
                "Edit the selected part of this pattern",
            )
        } else if self.document.edit_shared {
            (
                "Shared definition",
                "Shared",
                "Editing the definition affects all linked clips",
            )
        } else {
            ("This clip", "Clip", "Edit only this clip")
        };
        let detach = if compact {
            theme.icon_button(
                "source-detach",
                crate::ui::icons::Icon::Copy,
                "Detach as an independent pattern…",
            )
        } else {
            theme.ghost("source-detach", "Detach…")
        };
        div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap_1()
            .child(
                theme
                    .ghost("source-scope", if compact { short } else { label })
                    .when(compact, |button| button.px_1())
                    .tooltip(move |_, cx| crate::ui::controls::tip(theme, detail, cx))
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
                detach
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
