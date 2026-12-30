//! Dock visibility, editor selection and focus changes.
use crate::{
    app::preview::Preview,
    workspace::layout::{DockMode, EditorMode},
};
use gpui::{prelude::*, *};

pub fn dock_tabs(this: &Preview, cx: &mut Context<Preview>) -> Div {
    let t = this.theme;
    let mut tabs = div().flex().items_center().gap_1().flex_shrink_0();
    for (id, icon, tip, mode) in [
        (
            "dock-piano",
            crate::ui::icons::Icon::Piano,
            "Dock piano roll",
            DockMode::Piano,
        ),
        (
            "dock-mixer",
            crate::ui::icons::Icon::Effect,
            "Dock mixer",
            DockMode::Mixer,
        ),
        (
            "dock-split",
            crate::ui::icons::Icon::Split,
            "Dock piano and mixer",
            DockMode::Split,
        ),
    ] {
        tabs = tabs.child(
            t.icon_tool(
                id,
                icon,
                tip,
                this.workspace.dock_open && this.workspace.dock == mode,
            )
            .size(px(24.))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.workspace.dock_open = !this.workspace.dock_open || this.workspace.dock != mode;
                this.workspace.dock = mode;
                this.workspace.gesture = None;
                this.document.gesture = None;
                this.document.notes.marquee = None;
                cx.notify();
            })),
        );
    }
    tabs
}

impl Preview {
    pub fn toggle_editor(&mut self, mode: EditorMode, window: &mut Window, cx: &mut gpui::App) {
        if mode == EditorMode::Split {
            self.document.windows.hidden = true;
        }
        let floating = match mode {
            EditorMode::Piano => self
                .document
                .windows
                .piano_open
                .then_some(crate::workspace::windows::manager::WindowId::Piano),
            EditorMode::Mixer => self
                .document
                .windows
                .mixer_open
                .then_some(crate::workspace::windows::manager::WindowId::Mixer),
            EditorMode::Split => None,
        };
        if let Some(id) = floating {
            self.document.windows.toggle_maximize(id);
            return;
        }
        self.workspace.mode = if self.workspace.mode == mode {
            EditorMode::Split
        } else {
            mode
        };
        self.workspace.gesture = None;
        self.piano.tool_menu = None;
        self.document.gesture = None;
        self.document.notes.marquee = None;
        self.document.manager.searching = false;
        match self.workspace.mode {
            EditorMode::Piano => self.piano_focus.focus(window, cx),
            EditorMode::Mixer => self.mixer_focus.focus(window, cx),
            EditorMode::Split => self.workspace_focus.focus(window, cx),
        }
    }
}
