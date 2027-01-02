//! Delete the open module from the Code header, after a confirmation below it.
use super::tabs::relative;
use crate::{
    app::preview::Preview,
    document::wire::DocumentOperation,
    ui::{icons::Icon, notice::Tone},
};
use gpui::{prelude::*, *};

impl Preview {
    /// The open file when it is a module. The entry and the manifest belong to the project itself.
    fn open_module(&self) -> Option<&str> {
        let entry = self.document.view.as_ref()?.entry.as_deref()?;
        let path = self.code.file.as_deref()?;
        (path != entry && (path.ends_with(".ts") || path.ends_with(".mts"))).then_some(path)
    }

    fn removable_module(&self) -> Option<(&str, u64)> {
        let revision = self.document.view.as_ref()?.revision;
        let path = self.open_module()?;
        (self.code_open()
            && !self.close.open
            && self.document_ready()
            && self.code.seen == Some(revision)
            && self.code.next_file.is_none()
            && !self.code_commands_pending())
        .then_some((path, revision))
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

/// Stays in place while the draft syncs, so the header does not shift as the author types.
pub(super) fn button(this: &Preview, cx: &mut Context<Preview>) -> Option<Stateful<Div>> {
    let bounds = this.code.delete_bounds.clone();
    bounds.set(Bounds::default());
    this.open_module()?;
    let ready = this.removable_module().is_some();
    Some(
        this.theme
            .icon_button("code-delete-file", Icon::Trash, "Delete this module…")
            .relative()
            .child(
                canvas(move |area, _, _| bounds.set(area), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .size(px(22.))
            .flex_shrink_0()
            .when(!ready, |d| d.opacity(0.45))
            .on_click(cx.listener(|this, _, _, cx| this.review_module_deletion(cx))),
    )
}

/// Sits clear of the button that opened it. Double-clicking must not confirm.
pub(super) fn notice(this: &Preview, cx: &mut Context<Preview>) -> Option<Div> {
    let t = this.theme;
    let doc = this.document.view.as_ref()?;
    let file = relative(this.open_module()?, &doc.project_root);
    this.reviewing_module_deletion().then(|| {
        t.notice(
            Tone::Warning,
            format!("Delete {file}?"),
            "You can undo this.",
            1,
            &[],
        )
        .child(
            div()
                .flex()
                .gap_1()
                .flex_shrink_0()
                .child(
                    t.button("code-cancel-delete", "Cancel")
                        .h(px(24.))
                        .on_click(cx.listener(|this, _, _, cx| this.cancel_module_deletion(cx))),
                )
                .child(
                    t.button("code-confirm-delete", "Delete")
                        .h(px(24.))
                        .text_color(rgb(t.danger))
                        .on_click(cx.listener(|this, _, _, cx| this.confirm_module_deletion(cx))),
                ),
        )
    })
}
