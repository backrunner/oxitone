//! Window content composition, separate from geometry and chrome.
use crate::{
    app::preview::Preview,
    workspace::layout::{DockMode, EditorMode},
    workspace::windows::manager::WindowId,
};
use gpui::{prelude::*, *};

pub fn overlay(this: &mut Preview, cx: &mut Context<Preview>) -> Div {
    let mut layer = div().absolute().inset_0();
    if this.document.windows.hidden {
        return layer;
    }
    let mut open = Vec::new();
    if this.document.patterns_open {
        open.push(WindowId::Patterns);
    }
    if this.document.browser_open && !this.workspace.browser_docked {
        open.push(WindowId::Browser);
    }
    if this.document.automation.open {
        open.push(WindowId::Automation);
    }
    if this.document.manager.open {
        open.push(WindowId::Plugins);
    }
    if this.document.generators.open {
        open.push(WindowId::Generators);
    }
    if this.document.configuration.open {
        open.push(WindowId::Configuration);
    }
    if this.document.windows.piano_open {
        open.push(WindowId::Piano);
    }
    if this.document.windows.mixer_open {
        open.push(WindowId::Mixer);
    }
    open.extend(
        this.plugin_windows
            .values()
            .map(|entity| WindowId::Plugin(entity.entity_id().as_u64())),
    );
    open.sort_by_key(|id| this.document.windows.state(*id).z);
    this.document.windows.visible = open.clone();
    for id in open {
        let bounds = this.document.windows.bounds(id);
        let width = (bounds.width - 2.).max(1.);
        let height = (bounds.height - super::internal_frame::FRAME_HEIGHT).max(1.);
        let mut skin = None;
        let (title, content): (String, AnyElement) = match id {
            WindowId::Patterns => (
                "Patterns".into(),
                crate::pattern::rack::view(this, cx).into_any_element(),
            ),
            WindowId::Browser => (
                "Browser".into(),
                crate::browser::tree_view::body(this, cx).into_any_element(),
            ),
            WindowId::Automation => (
                "Automation".into(),
                this.automation_panel(cx).into_any_element(),
            ),
            WindowId::Plugins => ("Plugins".into(), this.plugin_manager(cx).into_any_element()),
            WindowId::Generators => (
                "Generators · MCP".into(),
                crate::generator::panel::view(this, cx),
            ),
            WindowId::Configuration => (
                this.configuration_title(),
                this.configuration_editor(cx).into_any_element(),
            ),
            WindowId::Piano => (
                format!(
                    "Piano roll · {}",
                    this.piano_pattern().map_or_else(
                        || "Pattern".into(),
                        |p| this.project.as_ref().unwrap().pattern_label(&p.id)
                    )
                ),
                crate::piano::view::view(this, width, cx).into_any_element(),
            ),
            WindowId::Mixer => (
                "Mixer".into(),
                crate::mixer::view::view(this, height, width, cx).into_any_element(),
            ),
            WindowId::Plugin(serial) => {
                let entity = this
                    .plugin_windows
                    .values()
                    .find(|entity| entity.entity_id().as_u64() == serial)
                    .unwrap()
                    .clone();
                entity.update(cx, |plugin, cx| {
                    if plugin.width != width || plugin.height != height {
                        plugin.width = width;
                        plugin.height = height;
                        cx.notify();
                    }
                });
                let plugin = entity.read(cx);
                skin = plugin.identity().map(|_| plugin.panel_theme());
                (plugin.title(), entity.into_any_element())
            }
        };
        layer = layer.child(crate::workspace::windows::internal_frame::view(
            this, id, title, content, skin, cx,
        ));
    }
    layer
}

impl Preview {
    pub fn close_internal(&mut self, id: WindowId, window: &mut Window, cx: &mut gpui::App) {
        match id {
            WindowId::Patterns => self.document.patterns_open = false,
            WindowId::Browser => self.document.browser_open = false,
            WindowId::Automation => self.document.automation.open = false,
            WindowId::Plugins => {
                self.document.manager.open = false;
                self.document.manager.searching = false;
            }
            WindowId::Generators => {
                self.document.generators.open = false;
                self.document.generators.active_input = None;
            }
            WindowId::Configuration => {
                self.document.configuration.open = false;
                self.document.configuration.input = None;
            }
            WindowId::Piano => self.document.windows.piano_open = false,
            WindowId::Mixer => self.document.windows.mixer_open = false,
            WindowId::Plugin(serial) => {
                self.plugin_windows
                    // Closing a panel cancels its unsubmitted pointer gesture.
                    .retain(|_, entity| entity.entity_id().as_u64() != serial);
                self.cancel_plugin_gesture();
                self.document.windows.forget(id);
            }
        }
        self.document.windows.visible.retain(|key| *key != id);
        self.document.windows.end_drag();
        if let Some(front) = self.document.windows.front() {
            self.document.windows.focus(front);
            match front {
                WindowId::Piano => self.piano_focus.focus(window, cx),
                WindowId::Mixer => self.mixer_focus.focus(window, cx),
                _ => self.workspace_focus.focus(window, cx),
            }
        } else {
            self.workspace_focus.focus(window, cx);
        }
    }

    pub fn float_editor(&mut self, mode: EditorMode) {
        let id = match mode {
            EditorMode::Piano => {
                self.document.windows.piano_open = true;
                WindowId::Piano
            }
            EditorMode::Mixer => {
                self.document.windows.mixer_open = true;
                WindowId::Mixer
            }
            EditorMode::Split => return,
        };
        self.workspace.mode = EditorMode::Split;
        self.document.windows.focus(id);
    }

    pub fn dock_editor(&mut self, id: WindowId, window: &mut Window, cx: &mut gpui::App) {
        self.close_internal(id, window, cx);
        self.workspace.mode = EditorMode::Split;
        self.workspace.dock = if id == WindowId::Piano {
            DockMode::Piano
        } else {
            DockMode::Mixer
        };
        self.workspace.dock_open = true;
    }
}
