//! Project source navigation shares the tab editor's document, conflict handling and undo queue.
mod model;
mod search;
mod view;

use crate::{app::preview::Preview, document::wire::DocumentView, workspace::layout::DIVIDER};
use gpui::*;
use model::Index;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};
pub(super) use view::{body, toggle};

const SPLIT: f32 = 480.;
const MIN: f32 = 124.;
const MAX: f32 = 312.;
const MIN_EDITOR: f32 = 320.;

pub(crate) struct Files {
    index: Index,
    revision: Option<(String, u64)>,
    paths: Vec<String>,
    entry: Option<String>,
    active: Option<String>,
    focus: Option<FocusHandle>,
    search: Option<search::Search>,
    scroll: UniformListScrollHandle,
    preference: Option<bool>,
    width: f32,
    narrow: bool,
    pub(crate) drawer: bool,
    pub(crate) visible: bool,
    pub(crate) button: Rc<Cell<Bounds<Pixels>>>,
    pub(crate) bounds: Rc<RefCell<HashMap<String, Bounds<Pixels>>>>,
}

impl Default for Files {
    fn default() -> Self {
        Self {
            index: Index::default(),
            revision: None,
            paths: Vec::new(),
            entry: None,
            active: None,
            focus: None,
            search: None,
            scroll: UniformListScrollHandle::default(),
            preference: None,
            width: 164.,
            narrow: false,
            drawer: false,
            visible: false,
            button: Default::default(),
            bounds: Default::default(),
        }
    }
}

impl Files {
    pub(super) fn activating(&mut self) {
        self.stop_search();
        self.drawer = false;
        self.active = None;
    }

    pub(crate) fn resize(&mut self, width: f32, max: f32) {
        self.width = width.clamp(MIN, max);
    }

    fn max_width(width: f32) -> f32 {
        (width - MIN_EDITOR - DIVIDER).clamp(MIN, MAX)
    }

    fn scroll_to_cursor(&self) {
        if self.index.len() > 0 {
            self.scroll
                .scroll_to_item(self.index.cursor, ScrollStrategy::Nearest);
        }
    }

    pub(super) fn sync(&mut self, doc: &DocumentView, file: Option<&str>, width: f32) {
        self.bounds.borrow_mut().clear();
        let changed = self
            .revision
            .as_ref()
            .is_none_or(|(s, _)| *s != doc.session_id);
        if changed {
            self.search = None;
            self.index = Index::default();
            self.scroll = UniformListScrollHandle::default();
            self.drawer = false;
            self.active = None;
        }
        if changed
            || self
                .revision
                .as_ref()
                .is_none_or(|(_, r)| *r != doc.revision)
        {
            self.revision = Some((doc.session_id.clone(), doc.revision));
            let paths = || doc.files.iter().map(|file| file.path.as_str());
            if changed
                || self.entry != doc.entry
                || !paths().eq(self.paths.iter().map(String::as_str))
            {
                self.entry = doc.entry.clone();
                self.paths = paths().map(str::to_owned).collect();
                self.index
                    .rebuild(&doc.project_root, doc.entry.as_deref(), paths());
                if self.visible {
                    self.scroll_to_cursor();
                }
            }
        }
        self.narrow = width < SPLIT;
        let searching = self.search.is_some();
        self.drawer = self.narrow && (self.drawer || searching);
        let visible = searching
            || self.drawer
            || (!self.narrow
                && self
                    .preference
                    .unwrap_or(self.paths.len() > 1 || doc.archive_path.is_some()));
        if visible && self.search.is_none() && (!self.visible || file != self.active.as_deref()) {
            self.active = file.map(str::to_owned);
            if let Some(file) = file {
                self.index.reveal(file);
                self.scroll_to_cursor();
            }
        }
        self.visible = visible;
    }
}

impl Preview {
    pub(crate) fn focus_code_files(
        &mut self,
        toggle: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let files = &mut self.code.tree;
        files.stop_search();
        let show = !toggle || !files.visible;
        if files.narrow {
            files.drawer = show;
        } else {
            files.preference = Some(show);
        }
        if show {
            self.code.focus_pending = false;
            files
                .focus
                .get_or_insert_with(|| cx.focus_handle())
                .focus(w, cx);
        } else {
            self.code.focus_pending = true;
        }
        cx.notify();
    }

    fn navigate_files(&mut self, key: &str, cx: &mut Context<Self>) {
        let files = &mut self.code.tree;
        if key == "escape" || key == "tab" {
            files.stop_search();
            files.drawer = false;
            self.code.focus_pending = true;
        } else if let Some(path) = files.index.navigate(key) {
            files.drawer = false;
            self.code.focus_pending = true;
            self.select_code_file(path, cx);
        } else {
            files.scroll_to_cursor();
        }
        cx.notify();
    }

    fn files_key(&mut self, event: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if self.file_search_focused(w, cx) {
            return;
        }
        if key.modifiers.platform || key.modifiers.control {
            return;
        }
        if !event.is_held || matches!(key.key.as_str(), "up" | "down") {
            self.navigate_files(key.key.as_str(), cx);
        }
        cx.stop_propagation();
    }
}
