//! Quick-open searches document paths without changing the editor's live buffer.
use super::Files;
use crate::{
    app::preview::Preview,
    ui::{
        icons::{icon, Icon},
        theme::Theme,
        tokens::font,
    },
};
use gpui::{prelude::*, *};
use gpui_component::{
    input::{Input, InputEvent, InputState},
    Sizable,
};

pub(super) struct Search {
    input: Entity<InputState>,
    _subscription: Subscription,
}

impl Files {
    pub(crate) fn search_input(&self) -> Option<&Entity<InputState>> {
        self.search.as_ref().map(|s| &s.input)
    }

    pub(in crate::document::code) fn stop_search(&mut self) {
        if self.search.take().is_some() {
            self.index.search(None);
            self.scroll_to_cursor();
        }
    }
}

impl Preview {
    pub(crate) fn file_search_focused(&self, window: &Window, cx: &App) -> bool {
        self.code_open()
            && self
                .code
                .tree
                .search_input()
                .is_some_and(|input| input.read(cx).focus_handle(cx).contains_focused(window, cx))
    }

    pub(crate) fn find_code_file(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(input) = self.code.tree.search_input() {
            input.update(cx, |input, cx| {
                input.focus_handle(cx).focus(w, cx);
                input.select_all(w, cx);
            });
            return;
        }
        self.code.focus_pending = false;
        let input = cx.new(|cx| InputState::new(w, cx).placeholder("Find files"));
        let subscription = cx.subscribe_in(&input, w, |this, input, event: &InputEvent, _, cx| {
            let files = &mut this.code.tree;
            if files.search_input() != Some(&input) {
                return;
            }
            match event {
                InputEvent::Change => {
                    files
                        .index
                        .search(Some(input.read(cx).value().trim().to_owned()));
                    files.scroll_to_cursor();
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => this.navigate_files("enter", cx),
                _ => {}
            }
        });
        let files = &mut self.code.tree;
        files.index.search(Some(String::new()));
        files.scroll_to_cursor();
        input.read(cx).focus_handle(cx).focus(w, cx);
        files.search = Some(Search {
            input,
            _subscription: subscription,
        });
        cx.notify();
    }

    fn file_filter_key(&mut self, event: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if key.modifiers.modified() || !matches!(key.key.as_str(), "up" | "down" | "escape" | "tab")
        {
            return;
        }
        let Some(input) = self.code.tree.search_input() else {
            return;
        };
        if input.update(cx, |input, cx| input.marked_text_range(w, cx).is_some()) {
            return;
        }
        self.navigate_files(&key.key, cx);
        cx.stop_propagation();
    }
}

pub(super) fn header(files: &Files, root: &str, t: Theme, cx: &Context<Preview>) -> Div {
    let bar = div()
        .flex()
        .items_center()
        .gap_1()
        .h(px(32.))
        .px_1()
        .flex_shrink_0()
        .text_size(px(font::SMALL));
    if let Some(input) = files.search_input() {
        return bar
            .capture_key_down(cx.listener(Preview::file_filter_key))
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(input)
                        .id("file-filter")
                        .small()
                        .h(px(24.))
                        .aria_label("Find source file by path")
                        .cleanable(true),
                ),
            )
            .child(
                t.icon_button("file-filter-close", Icon::Close, "Close search · Esc")
                    .size(px(21.))
                    .on_click(cx.listener(|this, _, _, cx| this.navigate_files("escape", cx))),
            );
    }
    bar.font_weight(FontWeight::SEMIBOLD)
        .child(icon(Icon::Folder, t.muted))
        .child(div().flex_1().min_w_0().truncate().child(root.to_owned()))
        .child(
            div()
                .text_size(px(font::CAPTION))
                .text_color(rgb(t.muted))
                .child(files.paths.len().to_string()),
        )
        .child(
            t.icon_button("code-find", Icon::Search, "Find file · ⌘P")
                .size(px(21.))
                .on_click(cx.listener(|this, _, w, cx| this.find_code_file(w, cx))),
        )
}
