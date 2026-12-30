//! Route keys to the foreground editor before falling back to transport commands.
use super::{preview::Preview, shortcuts::playback};
use gpui::*;

impl Preview {
    pub fn workspace_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A modal text field may pass an unbound key through the input.
        if self.document.export.open || self.generator_focused(window, cx) {
            return;
        }
        let key = &event.keystroke;
        let command = key.modifiers.platform || key.modifiers.control;
        if command && key.key == "e" && !key.modifiers.alt {
            if !event.is_held {
                if !key.modifiers.shift {
                    self.toggle_code(window, cx);
                } else if self.code_open() {
                    self.focus_code_files(false, window, cx);
                }
            }
            cx.stop_propagation();
            return;
        }
        if command
            && key.key == "p"
            && !key.modifiers.shift
            && !key.modifiers.alt
            && self.code_open()
        {
            if !event.is_held {
                self.find_code_file(window, cx);
            }
            cx.stop_propagation();
            return;
        }
        if command
            && key.modifiers.shift
            && !key.modifiers.alt
            && key.key == "r"
            && self.project.is_some()
        {
            if !event.is_held {
                self.open_export(cx);
                self.workspace_focus.focus(window, cx);
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if self.code_focused(window, cx)
            || self.workspace.chain.focused(window, cx)
            || self.file_search_focused(window, cx)
            || self
                .plugin_windows
                .values()
                .any(|p| p.read(cx).find_focused(window, cx))
        {
            if command && key.key == "s" {
                if !event.is_held {
                    self.save_with_code(cx);
                }
                cx.stop_propagation();
            }
            return;
        }
        if self.generator_picker_key(key.key.as_str()) {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if key.key == "escape" && self.document.plugin.gesture.is_some() {
            self.cancel_plugin_gesture();
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if (key.modifiers.platform || key.modifiers.control)
            && key.key == "w"
            && !self.document.windows.hidden
        {
            if let Some(id) = self.document.windows.visible.last().copied() {
                self.close_internal(id, window, cx);
                cx.stop_propagation();
                cx.notify();
                return;
            }
        }
        if key.key == "escape"
            && (self.document.mixer.insert.menu.is_some()
                || self.document.mixer.insert.drag.is_some()
                || self.document.mixer.insert.library.is_some())
        {
            self.document.mixer.insert.reset();
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if key.key == "escape" && self.document.windows.drag.is_some() {
            self.document.windows.cancel();
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if self.configuration_key(event, cx) {
            return;
        }
        if self.tempo_key(event) {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if self.plugin_search_key(event, cx) {
            return;
        }
        let key = &event.keystroke;
        if key.key == "escape" && self.workspace.gesture.is_some() {
            if let Some(crate::workspace::state::Gesture::Resize { region, .. }) =
                self.workspace.gesture.take()
            {
                crate::workspace::resize::apply(self, region, point(px(0.), px(0.)));
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if !key.modifiers.platform && !key.modifiers.control && !key.modifiers.alt {
            let mode = match key.key.as_str() {
                "f7" => Some(crate::workspace::layout::EditorMode::Piano),
                "f9" => Some(crate::workspace::layout::EditorMode::Mixer),
                "f5" => Some(crate::workspace::layout::EditorMode::Split),
                _ => None,
            };
            if let Some(mode) = mode {
                if !event.is_held {
                    self.toggle_editor(mode, window, cx);
                }
                cx.stop_propagation();
                cx.notify();
                return;
            }
        }
        if self.document.view.is_some()
            && (key.modifiers.platform || key.modifiers.control)
            && !key.modifiers.alt
        {
            let operation = match key.key.as_str() {
                "s" => Some(crate::document::wire::DocumentOperation::Save),
                "z" if key.modifiers.shift => Some(crate::document::wire::DocumentOperation::Redo),
                "z" => Some(crate::document::wire::DocumentOperation::Undo),
                _ => None,
            };
            if let Some(operation) = operation {
                if !event.is_held {
                    self.after_code(operation, cx);
                }
                cx.stop_propagation();
                cx.notify();
                return;
            }
        }
        if key.key == "escape"
            && (self.document.gesture.is_some()
                || self.document.notes.marquee.is_some()
                || self.document.automation.gesture.is_some()
                || self.document.browser.drag.is_some()
                || self.document.playlist.brush.is_some()
                || self.document.playlist.drag.is_some())
            || key.key == "escape" && self.document.mixer.gesture.is_some()
        {
            self.document.gesture = None;
            self.document.notes.marquee = None;
            self.document.automation.gesture = None;
            self.document.playlist.drag = None;
            self.document.browser.drag = None;
            self.document.playlist.brush = None;
            self.cancel_mix_gesture();
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if self.show_shortcuts {
            if key.key == "escape" || key.key == "?" {
                self.show_shortcuts = false;
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let plain = !key.modifiers.platform && !key.modifiers.control && !key.modifiers.alt;
        if self.workspace_focus.is_focused(window) && self.playlist_key(event) {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if self.workspace_focus.is_focused(window) && self.browser_key(event, cx) {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if plain && (key.key == "?" || (key.key == "/" && key.modifiers.shift)) {
            self.show_shortcuts = true;
            self.workspace_focus.focus(window, cx);
        } else if let Some(shortcut) = playback(key) {
            if !event.is_held || shortcut.repeats() {
                self.playback_shortcut(shortcut);
            }
        } else {
            return;
        }
        cx.stop_propagation();
        cx.notify();
    }
}
