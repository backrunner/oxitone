//! Side-by-side code panel: file tabs, sync state, conflict choice and the editor.
use crate::ui::tokens::font;
use crate::{
    app::preview::Preview,
    document::code::theme::{editor_background, MONO_FONT},
    ui::icons::{icon, Icon},
    ui::notice::Tone,
};
use gpui::{prelude::*, *};
use gpui_component::input::Input;

impl Preview {
    /// Editor sync state for the panel chip; Document states take priority.
    fn code_state(&self) -> (&'static str, u32) {
        let t = self.theme;
        let view = self.document.view.as_ref();
        if self.code.conflict.is_some() {
            ("Conflict", t.danger)
        } else if view.is_some_and(|v| v.status == "invalid") {
            ("Invalid code", t.danger)
        } else if self.code.dirty {
            if self.code.request.is_some() {
                ("Syncing", t.gold)
            } else {
                ("Editing", t.gold)
            }
        } else if view.is_some_and(|v| v.modified) {
            ("Unsaved", t.gold)
        } else {
            ("Saved", t.accent)
        }
    }
}

pub fn view(
    this: &mut Preview,
    window: &mut Window,
    cx: &mut Context<Preview>,
) -> impl IntoElement {
    this.sync_code(window, cx);
    let t = this.theme;
    let width = this.code.width;
    let (root, entry, paths) = this.document.view.as_ref().map_or_else(
        || (String::new(), None, Vec::new()),
        |v| {
            let paths = v.files.iter().map(|f| f.path.clone()).collect();
            (v.project_root.clone(), v.entry.clone(), paths)
        },
    );
    let files = tab_order(paths, entry.as_deref(), this.code.file.as_deref());
    let (state, color) = this.code_state();
    let mut tabs = div()
        .id("code-file-tabs")
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .items_center()
        .gap_1()
        .overflow_x_scroll();
    for path in files {
        let selected = this.code.file.as_deref() == Some(path.as_str());
        let name = relative(&path, &root);
        let target = path.clone();
        tabs = tabs.child(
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
            .on_click(cx.listener(move |this, _, _, cx| {
                this.select_code_file(target.clone(), cx);
            })),
        );
    }
    let header = div()
        .h(px(38.))
        .flex_shrink_0()
        .px_2()
        .flex()
        .items_center()
        .gap_2()
        .bg(rgb(t.panel))
        .border_b_1()
        .border_color(rgb(t.border))
        .child(icon(Icon::Code, t.accent))
        .child(
            div()
                .text_size(px(font::BODY))
                .font_weight(FontWeight::SEMIBOLD)
                .flex_shrink_0()
                .child("Code"),
        )
        .child(tabs)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .flex_shrink_0()
                .text_size(px(font::CAPTION))
                .text_color(rgb(t.muted))
                .child(div().size(px(7.)).rounded_full().bg(rgb(color)))
                .child(state),
        )
        .child(
            t.button("code-save", "Save")
                .h(px(24.))
                .opacity(if this.document_ready() || this.code.dirty {
                    1.
                } else {
                    0.45
                })
                .tooltip(move |_, cx| crate::ui::controls::tip(t, "Save · ⌘S", cx))
                .on_click(cx.listener(|this, _, _, cx| this.save_with_code(cx))),
        )
        .child(
            t.icon_button("code-close", Icon::Close, "Close code editor")
                .size(px(24.))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.flush_code(cx);
                    this.document.show_code = false;
                    this.workspace_focus.focus(window);
                    cx.notify();
                })),
        );
    let mut panel = div()
        .id("code-panel")
        .w(px(width))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(rgb(editor_background(t)))
        .border_l_1()
        .border_color(rgb(t.border))
        .child(header);
    if this.code.conflict.is_some() {
        panel = panel.child(
            div().p_2().flex_shrink_0().child(
                t.notice(
                    Tone::Warning,
                    "This file changed in the DAW while you were editing",
                    "Keep your text to replace the DAW change, or load the DAW version.",
                    2,
                    &[],
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .flex_shrink_0()
                        .child(
                            t.primary("code-keep", "Keep mine")
                                .h(px(24.))
                                .on_click(cx.listener(|this, _, _, cx| this.keep_code(cx))),
                        )
                        .child(
                            t.button("code-use-daw", "Use DAW version")
                                .h(px(24.))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.use_document_code(window, cx)
                                })),
                        ),
                ),
            ),
        );
    }
    let editor = match &this.code.input {
        Some(input) => div().flex_1().min_h_0().child(
            Input::new(input)
                .appearance(false)
                .h_full()
                .font_family(MONO_FONT)
                .text_size(px(font::BODY)),
        ),
        None => div().flex_1().p_4().child(
            div()
                .text_size(px(font::SMALL))
                .text_color(rgb(t.muted))
                .child("Waiting for project source…"),
        ),
    };
    let breadcrumb = this
        .pattern_site()
        .filter(|site| this.code.file.as_deref() == Some(site.file_name.as_str()))
        .map(|site| {
            // Source expressions span lines; show one collapsed, bounded line.
            let expression: String = site
                .expression
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(160)
                .collect();
            format!("{} · {expression}", site.label)
        });
    panel.child(editor).when_some(breadcrumb, |d, text| {
        d.child(
            div()
                .h(px(24.))
                .flex_shrink_0()
                .overflow_hidden()
                .px_3()
                .flex()
                .items_center()
                .bg(rgb(t.panel))
                .border_t_1()
                .border_color(rgb(t.border))
                .font_family(MONO_FONT)
                .text_size(px(font::CAPTION))
                .text_color(rgb(t.muted))
                .child(div().truncate().child(text)),
        )
    })
}

/// Entry first, then the open file, then the rest in Document order, so the
/// active tab is visible even when a project has many modules.
fn tab_order(paths: Vec<String>, entry: Option<&str>, open: Option<&str>) -> Vec<String> {
    let mut ordered: Vec<String> = [entry, open]
        .into_iter()
        .flatten()
        .filter(|p| paths.iter().any(|path| path == p))
        .map(str::to_owned)
        .collect();
    ordered.dedup();
    let rest: Vec<String> = paths.into_iter().filter(|p| !ordered.contains(p)).collect();
    ordered.extend(rest);
    ordered
}

fn relative(path: &str, root: &str) -> String {
    std::path::Path::new(path)
        .strip_prefix(root)
        .map_or_else(|_| path.to_owned(), |p| p.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::{relative, tab_order};

    #[test]
    fn entry_and_open_file_lead_the_tabs() {
        let paths = vec!["/p/a.ts".into(), "/p/full/b.ts".into(), "/p/main.ts".into()];
        assert_eq!(
            tab_order(paths.clone(), Some("/p/main.ts"), Some("/p/full/b.ts")),
            ["/p/main.ts", "/p/full/b.ts", "/p/a.ts"]
        );
        assert_eq!(
            tab_order(paths, Some("/p/main.ts"), Some("/p/main.ts"))[0],
            "/p/main.ts"
        );
        assert_eq!(relative("/p/full/b.ts", "/p"), "full/b.ts");
        assert_eq!(relative("/x/c.ts", "/p"), "/x/c.ts");
    }
}
