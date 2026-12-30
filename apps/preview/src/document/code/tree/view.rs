//! The source list shares the editor column on small windows.
use super::{model::name, search::header, Files};
use crate::{
    app::preview::{alpha, Preview},
    document::code::tabs::relative,
    ui::{
        controls::tip,
        icons::{icon, Icon},
        tokens::font,
    },
    workspace::{
        resize::{divider, Resize},
        state::Axis,
    },
};
use gpui::{prelude::*, *};

pub(in crate::document::code) fn toggle(this: &Preview, cx: &Context<Preview>) -> Stateful<Div> {
    let button = this.code.tree.button.clone();
    this.theme
        .icon_tool(
            "code-files",
            Icon::Folder,
            "Project files · ⇧⌘E",
            this.code.tree.visible,
        )
        .size(px(26.))
        .flex_shrink_0()
        .relative()
        .child(
            canvas(move |area, _, _| button.set(area), |_, _, _, _| {})
                .absolute()
                .size_full(),
        )
        .on_click(cx.listener(|this, _, w, cx| this.focus_code_files(true, w, cx)))
}

pub(in crate::document::code) fn body(
    this: &mut Preview,
    width: f32,
    editor: Div,
    cx: &mut Context<Preview>,
) -> Div {
    let body = div().relative().flex().flex_1().min_h_0().overflow_hidden();
    if !this.code.tree.visible {
        return body.child(editor);
    }
    let max = Files::max_width(width);
    let tree = this.code.tree.width.min(max);
    if this.code.tree.drawer {
        let backdrop = div()
            .id("files-backdrop")
            .absolute()
            .inset_0()
            .size_full()
            .occlude()
            .bg(alpha(0, 0.32))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.navigate_files("escape", cx);
                    cx.stop_propagation();
                }),
            );
        body.child(editor).child(backdrop).child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .bottom_0()
                .occlude()
                .child(list(this, (width - 52.).min(280.), cx)),
        )
    } else {
        body.child(list(this, tree, cx))
            .child(divider(
                "code-tree-width",
                Axis::Horizontal,
                Resize::CodeTree { width: tree, max },
                this,
                cx,
            ))
            .child(editor)
    }
}

fn list(this: &mut Preview, width: f32, cx: &mut Context<Preview>) -> Stateful<Div> {
    let t = this.theme;
    let files = &mut this.code.tree;
    let handle = files.focus.get_or_insert_with(|| cx.focus_handle()).clone();
    let root = this
        .document
        .view
        .as_ref()
        .map(|doc| name(doc.archive_path.as_deref().unwrap_or(&doc.project_root)))
        .unwrap_or("Project");
    let title = header(files, root, t, cx);
    let rows = uniform_list(
        "project-source-files",
        files.index.len(),
        cx.processor(|this, range: std::ops::Range<usize>, window, cx| {
            let focused = this
                .code
                .tree
                .focus
                .as_ref()
                .is_some_and(|h| h.contains_focused(window, cx));
            range.map(|i| row(this, i, focused, cx)).collect::<Vec<_>>()
        }),
    )
    .track_scroll(&files.scroll)
    .flex_1()
    .min_h_0()
    .w_full();
    div()
        .id("code-file-tree")
        .w(px(width))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(rgb(t.panel))
        .track_focus(&handle)
        .on_key_down(cx.listener(Preview::files_key))
        .child(title)
        .when(files.index.len() == 0, |d| {
            d.child(
                div()
                    .p_2()
                    .text_size(px(font::SMALL))
                    .text_color(rgb(t.muted))
                    .child(if files.search.is_some() {
                        "No matches"
                    } else {
                        "No source files"
                    }),
            )
        })
        .child(rows)
}

fn row(this: &Preview, i: usize, focused: bool, cx: &Context<Preview>) -> Stateful<Div> {
    let t = this.theme;
    let files = &this.code.tree;
    let item = files.index.row(i).expect("visible file tree row");
    let doc = this.document.view.as_ref().expect("code panel document");
    let path = relative(&item.path, &doc.project_root);
    let selected = this.code.file.as_deref() == Some(&item.path);
    let cursor = focused && i == files.index.cursor;
    let problem = this
        .code_diagnostic()
        .and_then(|d| d.location.as_ref())
        .is_some_and(|loc| loc.file == item.path)
        || doc.conflicts.iter().any(|c| c.path == item.path)
        || (selected && this.code.conflict.is_some());
    let title = if item.entry {
        format!("{path} · Entry point")
    } else {
        path.clone()
    };
    let color = if problem {
        t.danger
    } else if selected {
        t.accent
    } else {
        t.text
    };
    let target = item.path.clone();
    let bounds = files.bounds.clone();
    let (label, indent) = if files.search.is_some() {
        (path.clone(), 5.)
    } else {
        (item.label.clone(), 5. + 11. * item.depth.min(5) as f32)
    };
    let mut line = div()
        .id(SharedString::from(format!("source-{path}")))
        .relative()
        .flex()
        .items_center()
        .gap(px(4.))
        .w_full()
        .h(px(26.))
        .pl(px(indent))
        .pr(px(5.))
        .text_size(px(font::SMALL))
        .text_color(rgb(color))
        .cursor_pointer()
        .border_1()
        .border_color(alpha(t.accent, if cursor { 0.75 } else { 0. }))
        .when(selected, |row| row.bg(alpha(t.accent, 0.12)))
        .when(!selected, |row| {
            row.hover(move |d| d.bg(rgb(t.button_hover)))
        })
        .child(
            canvas(
                move |area, _, _| {
                    bounds.borrow_mut().insert(path.clone(), area);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0()
            .size_full(),
        );
    if item.directory {
        let arrow = if files.index.closed(item) {
            Icon::Right
        } else {
            Icon::ChevronDown
        };
        line = line
            .child(icon(arrow, t.muted))
            .font_weight(FontWeight::SEMIBOLD);
    } else {
        let json = item.label.ends_with(".json");
        line = line.child(
            div()
                .w(px(18.))
                .flex_shrink_0()
                .text_center()
                .text_size(px(font::CAPTION))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(if json { t.gold } else { t.accent }))
                .child(if json { "{ }" } else { "TS" }),
        );
    }
    line.child(
        div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis_middle()
            .child(label),
    )
    .when(problem, |d| d.child(icon(Icon::Alert, t.danger)))
    .when(!problem && selected && this.code.dirty, |d| {
        d.child(div().size(px(6.)).rounded_full().bg(rgb(t.gold)))
    })
    .when(
        !problem && item.entry && !(selected && this.code.dirty),
        |d| {
            d.child(
                div()
                    .flex_shrink_0()
                    .text_color(rgb(t.muted))
                    .text_size(px(font::CAPTION))
                    .child("Entry"),
            )
        },
    )
    .tooltip(move |_, cx| tip(t, title.clone(), cx))
    .on_click(cx.listener(move |this, _, w, cx| {
        let files = &mut this.code.tree;
        if !files.index.row(i).is_some_and(|r| r.path == target) {
            return;
        }
        if let Some(handle) = &files.focus {
            handle.focus(w, cx);
        }
        files.index.cursor = i;
        this.navigate_files("enter", cx);
        cx.stop_propagation();
    }))
}
