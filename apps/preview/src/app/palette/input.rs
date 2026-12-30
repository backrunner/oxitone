//! Keyboard capture. An open palette consumes every key, so typing never edits the song.
use super::catalog::entries;
use crate::app::preview::Preview;
use gpui::*;

impl Preview {
    pub(crate) fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.menu_command_available() || self.project.is_none() {
            return;
        }
        crate::app::pointer_capture::cancel(self);
        self.piano.tool_menu = None;
        self.palette.open = true;
        self.palette.query.clear();
        self.palette.selected = 0;
        self.palette.scroll.set_offset(point(px(0.), px(0.)));
        self.workspace_focus.focus(window, cx);
        cx.notify();
    }

    pub(crate) fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette.open = false;
        self.workspace_focus.focus(window, cx);
        cx.notify();
    }

    pub(crate) fn run_palette_at(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(entry) = entries(self).into_iter().nth(index) else {
            return;
        };
        self.palette.open = false;
        self.run_palette(entry.run, window, cx);
    }

    pub(crate) fn palette_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = &event.keystroke;
        let command = key.modifiers.platform || key.modifiers.control;
        let selected = self.palette.selected;
        match key.key.as_str() {
            "escape" => return self.close_palette(window, cx),
            "k" if command && !event.is_held => return self.close_palette(window, cx),
            "enter" => {
                if !event.is_held {
                    self.run_palette_at(selected, window, cx);
                }
                return;
            }
            "down" => {
                self.palette.selected = (selected + 1).min(entries(self).len().saturating_sub(1));
            }
            "up" => self.palette.selected = selected.saturating_sub(1),
            "backspace" => {
                if command {
                    self.palette.query.clear();
                } else {
                    self.palette.query.pop();
                }
                self.palette.selected = 0;
            }
            "v" if command => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.type_in_palette(&text);
                }
            }
            _ if command || key.modifiers.alt => {}
            _ => {
                if let Some(text) = key.key_char.clone() {
                    self.type_in_palette(&text);
                }
            }
        }
        self.palette.scroll.scroll_to_item(self.palette.selected);
        cx.notify();
    }

    fn type_in_palette(&mut self, text: &str) {
        let query = &mut self.palette.query;
        let room = 80_usize.saturating_sub(query.chars().count());
        query.extend(text.chars().filter(|c| !c.is_control()).take(room));
        self.palette.selected = 0;
    }
}
