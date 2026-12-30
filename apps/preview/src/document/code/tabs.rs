//! File navigation and creation use only paths projected by the Document Service.
use crate::{
    app::preview::Preview,
    document::{code::theme::MONO_FONT, wire::DocumentOperation},
    ui::tokens::font,
};
use gpui::{prelude::*, *};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

fn next_module(entry: &str, paths: impl Iterator<Item = impl AsRef<str>>) -> Option<String> {
    let parent = Path::new(entry).parent()?;
    let existing: HashSet<_> = paths.map(|p| p.as_ref().to_lowercase()).collect();
    (1..=existing.len() + 1)
        .map(|i| {
            parent
                .join(format!("part-{i}.ts"))
                .to_string_lossy()
                .into_owned()
        })
        .find(|path| !existing.contains(&path.to_lowercase()))
}

impl Preview {
    pub(crate) fn create_code_module(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.document.view.as_ref() else {
            return;
        };
        if self.code.creating.is_some()
            || self
                .code
                .commands
                .iter()
                .any(|op| matches!(op, DocumentOperation::CreateFile { .. }))
        {
            return;
        }
        // A starter's project root contains its manifest, while only src/ is writable.
        let Some(entry) = view.entry.as_deref().or_else(|| {
            view.files
                .iter()
                .find(|f| f.path.ends_with(".ts") || f.path.ends_with(".mts"))
                .map(|f| f.path.as_str())
        }) else {
            return;
        };
        let sibling = self
            .code
            .file
            .as_deref()
            .filter(|path| {
                (path.ends_with(".ts") || path.ends_with(".mts"))
                    && view.files.iter().any(|f| f.path == *path)
            })
            .unwrap_or(entry);
        let Some(file_name) = next_module(sibling, view.files.iter().map(|f| &f.path)) else {
            return;
        };
        self.code.tree.activating();
        self.after_code(
            DocumentOperation::CreateFile {
                file_name,
                text: "export {};\n".into(),
            },
            cx,
        );
    }
}

pub(super) fn view(this: &Preview, cx: &mut Context<Preview>) -> impl IntoElement {
    let t = this.theme;
    let (root, entry, paths, more) = this.document.view.as_ref().map_or_else(
        || (String::new(), None, Vec::new(), false),
        |v| {
            // The search list is virtualized. Avoid rebuilding thousands of buttons
            // on every transport frame when a large project's tree is collapsed.
            let more = !this.code.tree.visible && v.files.len() > 12;
            let paths = if this.code.tree.visible || more {
                [this.code.file.clone(), v.entry.clone()]
                    .into_iter()
                    .flatten()
                    .collect()
            } else {
                v.files.iter().map(|f| f.path.clone()).collect()
            };
            (v.project_root.clone(), v.entry.clone(), paths, more)
        },
    );
    let files = tab_order(paths, entry.as_deref(), this.code.file.as_deref());
    let labels = tab_labels(&files, &root);
    let mut tabs = div()
        .id("code-file-tabs")
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .items_center()
        .gap_1()
        .overflow_x_scroll();
    for (path, name) in files.into_iter().zip(labels) {
        let selected = this.code.file.as_deref() == Some(path.as_str());
        let full_name = relative(&path, &root);
        let target = path.clone();
        let tab = div().flex().items_center().flex_shrink_0().child(
            t.tool(
                SharedString::from(format!("code-file-{path}")),
                name,
                selected,
            )
            .h(px(24.))
            .px_2()
            .text_size(px(font::SMALL))
            .font_family(MONO_FONT)
            .flex_shrink_0()
            .tooltip(move |_, cx| crate::ui::controls::tip(t, full_name.clone(), cx))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.select_code_file(target.clone(), cx);
            })),
        );
        tabs = tabs.child(tab);
    }

    tabs.when(more, |tabs| {
        tabs.child(
            t.ghost("more-code-files", "All files…")
                .h(px(24.))
                .text_size(px(font::SMALL))
                .flex_shrink_0()
                .on_click(cx.listener(|this, _, window, cx| this.find_code_file(window, cx))),
        )
    })
}

/// Keep the entry and active source together and group other modules ahead of the manifest.
fn tab_order(paths: Vec<String>, entry: Option<&str>, open: Option<&str>) -> Vec<String> {
    let mut ordered: Vec<String> = [entry, open]
        .into_iter()
        .flatten()
        .filter(|p| paths.iter().any(|path| path == p))
        .map(str::to_owned)
        .collect();
    ordered.dedup();
    let mut rest: Vec<String> = paths.into_iter().filter(|p| !ordered.contains(p)).collect();
    rest.sort_by_key(|path| path.ends_with("/oxitone.json"));
    ordered.extend(rest);
    ordered
}

fn tab_labels(paths: &[String], root: &str) -> Vec<String> {
    let mut counts = HashMap::new();
    for path in paths {
        *counts.entry(Path::new(path).file_name()).or_insert(0) += 1;
    }
    paths
        .iter()
        .map(|path| {
            let name = Path::new(path).file_name();
            match name {
                Some(label) if counts[&name] == 1 => label.to_string_lossy().into_owned(),
                _ => relative(path, root),
            }
        })
        .collect()
}

pub(super) fn relative(path: &str, root: &str) -> String {
    std::path::Path::new(path)
        .strip_prefix(root)
        .map_or_else(|_| path.to_owned(), |p| p.to_string_lossy().into_owned())
}

#[cfg(test)]
#[path = "../../../tests/unit/document/code/tabs.rs"]
mod tests;
