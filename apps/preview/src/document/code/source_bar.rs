//! The active path and source actions live outside the strip of navigable tabs.
use super::{tabs::relative, theme::MONO_FONT};
use crate::{app::preview::Preview, document::wire::DocumentOperation, ui::tokens::font};
use gpui::{prelude::*, *};

impl Preview {
    fn removable_module(&self) -> Option<(&str, u64)> {
        let view = self.document.view.as_ref()?;
        let path = self.code.file.as_deref()?;
        let entry = view.entry.as_deref()?;
        (self.code_open()
            && !self.close.open
            && self.document_ready()
            && self.code.seen == Some(view.revision)
            && self.code.next_file.is_none()
            && !self.code_commands_pending()
            && path != entry
            && (path.ends_with(".ts") || path.ends_with(".mts")))
        .then_some((path, view.revision))
    }

    pub(crate) fn reviewing_module_deletion(&self) -> bool {
        self.code.deleting.as_ref().is_some_and(|(path, revision)| {
            self.removable_module() == Some((path.as_str(), *revision))
        })
    }

    pub(crate) fn review_module_deletion(&mut self, cx: &mut Context<Self>) {
        self.refresh_code_dirty(cx);
        self.code.deleting = self
            .removable_module()
            .map(|(path, revision)| (path.to_owned(), revision));
        cx.notify();
    }

    pub(crate) fn confirm_module_deletion(&mut self, cx: &mut Context<Self>) {
        self.refresh_code_dirty(cx);
        if let Some((file_name, revision)) = self.code.deleting.take() {
            if self.removable_module() == Some((&file_name, revision)) {
                self.document_request(DocumentOperation::DeleteFile { file_name });
            }
        }
        cx.notify();
    }

    pub(crate) fn cancel_module_deletion(&mut self, cx: &mut Context<Self>) {
        self.code.deleting = None;
        cx.notify();
    }
}

pub(super) fn view(this: &Preview, cx: &mut Context<Preview>) -> impl IntoElement {
    let t = this.theme;
    let (Some(doc), Some(path)) = (&this.document.view, &this.code.file) else {
        return div();
    };
    let file = relative(path, &doc.project_root);
    let reviewing = this.reviewing_module_deletion();
    let diagnostic = this.code_diagnostic();
    let caption = if reviewing {
        format!("Delete {file}?")
    } else if let Some(error) = diagnostic {
        error.display_message(&doc.project_root)
    } else if let Some(site) = this.pattern_site().filter(|site| &site.file_name == path) {
        let expression: String = site.expression.chars().take(160).collect();
        format!(
            "{file}  ·  {}  ·  {}",
            site.label,
            expression.split_whitespace().collect::<Vec<_>>().join(" ")
        )
    } else {
        file
    };
    let bar = div()
        .h(px(28.))
        .flex_shrink_0()
        .px_2()
        .flex()
        .gap_1()
        .items_center()
        .bg(rgb(t.panel))
        .border_t_1()
        .border_color(rgb(t.border))
        .text_size(px(font::CAPTION))
        .text_color(rgb(if reviewing || diagnostic.is_some() {
            t.danger
        } else {
            t.muted
        }))
        .child(
            div()
                .id("code-source-path")
                .flex_1()
                .min_w_0()
                .font_family(MONO_FONT)
                .truncate()
                .child(caption.clone())
                .tooltip(move |_, cx| crate::ui::controls::tip(t, caption.clone(), cx)),
        );
    let action = |id: &'static str, label: &'static str| {
        t.ghost(id, label)
            .flex_shrink_0()
            .h(px(21.))
            .px_2()
            .text_size(px(font::CAPTION))
    };
    if reviewing {
        // Keep Cancel under the original pointer target. Double-clicking must not confirm.
        bar.child(
            action("code-confirm-delete", "Delete")
                .text_color(rgb(t.danger))
                .on_click(cx.listener(|this, _, _, cx| this.confirm_module_deletion(cx))),
        )
        .child(
            action("code-cancel-delete", "Cancel")
                .min_w(px(84.))
                .on_click(cx.listener(|this, _, _, cx| this.cancel_module_deletion(cx))),
        )
    } else if diagnostic.is_some_and(|error| error.location.is_some()) {
        bar.child(
            action("code-show-error", "Show error")
                .on_click(cx.listener(|this, _, window, cx| this.show_code_error(window, cx))),
        )
    } else if this.removable_module().is_some() {
        bar.child(
            action("code-delete-file", "Delete file…")
                .tooltip(move |_, cx| {
                    crate::ui::controls::tip(t, "Remove this module from the project draft", cx)
                })
                .on_click(cx.listener(|this, _, _, cx| this.review_module_deletion(cx))),
        )
    } else {
        bar
    }
}
