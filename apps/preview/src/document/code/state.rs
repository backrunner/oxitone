//! State of the live code buffer and pending document actions.
use super::{
    position::Position,
    sync::{Conflict, FileSync},
};
use crate::document::wire::DocumentOperation;
use gpui::*;
use gpui_component::input::EditorState;
use std::collections::{HashMap, VecDeque};

pub struct CodeEditor {
    pub(crate) tree: super::tree::Files,
    pub add_bounds: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
    pub delete_bounds: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
    pub input: Option<Entity<EditorState>>,
    pub file: Option<String>,
    pub(super) sync: FileSync,
    pub conflict: Option<Conflict>,
    pub request: Option<String>,
    pub dirty: bool,
    pub(super) flush_pending: bool,
    pub(super) commands: VecDeque<DocumentOperation>,
    pub(super) next_file: Option<String>,
    pub(super) creating: Option<(String, String)>,
    pub(super) deleting: Option<(String, u64)>,
    pub focus_pending: bool,
    pub width: f32,
    pub(super) generation: u64,
    pub(crate) seen: Option<u64>,
    pub(super) positions: HashMap<String, Position>,
    pub(super) review_reconnect: bool,
    pub(super) subscription: Option<Subscription>,
}

impl Default for CodeEditor {
    fn default() -> Self {
        Self {
            tree: Default::default(),
            add_bounds: Default::default(),
            delete_bounds: Default::default(),
            input: None,
            file: None,
            sync: FileSync::default(),
            conflict: None,
            request: None,
            dirty: false,
            flush_pending: false,
            commands: VecDeque::new(),
            next_file: None,
            creating: None,
            deleting: None,
            focus_pending: false,
            width: 632.,
            generation: 0,
            seen: None,
            positions: HashMap::new(),
            review_reconnect: false,
            subscription: None,
        }
    }
}

impl CodeEditor {
    /// Never replay an old request, scheduled edit or Save into a replacement service.
    pub(crate) fn disconnect(&mut self, modified: bool) {
        self.review_reconnect =
            self.input.is_some() && (modified || self.dirty || self.request.is_some());
        self.generation += 1;
        self.sync.rejected();
        self.request = None;
        self.seen = None;
        self.creating = None;
        self.deleting = None;
        self.next_file = None;
        self.flush_pending = false;
        self.commands.clear();
        self.positions.clear();
    }
}
