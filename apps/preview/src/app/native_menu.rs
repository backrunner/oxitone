//! Infrequent commands live in native menus and use the same document/transport paths.
use crate::{
    app::about::{Quit, ShowAbout, ShowShortcuts},
    app::preview::Preview,
    document::wire::DocumentOperation,
};
use gpui::*;

actions!(
    oxitone,
    [
        SaveProject,
        SaveCopy,
        ExportAudio,
        UndoEdit,
        RedoEdit,
        ToggleLoop,
        CommandPalette
    ]
);

pub fn install(standalone: bool, cx: &mut App) {
    use crate::desktop::actions::*;
    let mut file = Vec::new();
    if standalone {
        file.extend([
            MenuItem::action("New Project…", NewProject),
            MenuItem::action("New TypeScript Folder…", NewFolder),
            MenuItem::action("New from Glass Harbor…", NewDemo),
            MenuItem::action("Open Project…", OpenProject),
            MenuItem::separator(),
        ]);
    }
    file.extend([
        MenuItem::action("Save", SaveProject),
        MenuItem::action("Save a Copy as .oxi…", SaveCopy),
        MenuItem::action("Reveal in Finder", RevealProject),
        MenuItem::separator(),
        MenuItem::action("Export Audio…", ExportAudio),
    ]);
    cx.set_menus(vec![
        Menu {
            disabled: false,
            name: "Oxitone".into(),
            items: vec![
                MenuItem::action("About Oxitone", ShowAbout),
                MenuItem::separator(),
                MenuItem::action("Quit Oxitone", Quit),
            ],
        },
        Menu {
            disabled: false,
            name: "File".into(),
            items: file,
        },
        Menu {
            disabled: false,
            name: "Edit".into(),
            items: vec![
                MenuItem::action("Undo", UndoEdit),
                MenuItem::action("Redo", RedoEdit),
                MenuItem::separator(),
                MenuItem::action("Command Palette…", CommandPalette),
            ],
        },
        Menu {
            disabled: false,
            name: "Playback".into(),
            items: vec![MenuItem::action("Toggle loop", ToggleLoop)],
        },
        Menu {
            disabled: false,
            name: "Help".into(),
            items: vec![MenuItem::action("Keyboard shortcuts", ShowShortcuts)],
        },
    ]);
}

impl Preview {
    pub(crate) fn menu_command_available(&self) -> bool {
        !self.close.open
            && !self.document.export.open
            && !self.show_about
            && !self.show_shortcuts
            && !self.palette.open
            && self.view_menu.selected.is_none()
            && self.pattern_picker.selected.is_none()
            && self.document.tempo.input.is_none()
            && self.document.configuration.input.is_none()
            && !self.document.manager.searching
    }

    fn menu_document_operation(&mut self, operation: DocumentOperation, cx: &mut Context<Self>) {
        if self.menu_command_available() {
            self.after_code(operation, cx);
        }
    }

    pub fn save_project_action(&mut self, _: &SaveProject, _: &mut Window, cx: &mut Context<Self>) {
        if self.menu_command_available() {
            self.save_with_code(cx);
        }
    }

    pub fn save_copy_action(&mut self, _: &SaveCopy, _: &mut Window, cx: &mut Context<Self>) {
        self.prompt_save_copy(cx);
    }

    pub fn prompt_save_copy(&mut self, cx: &mut Context<Self>) {
        if !self.menu_command_available() {
            return;
        }
        let Some(view) = self.document.view.as_ref() else {
            return;
        };
        if matches!(view.status.as_str(), "closed" | "conflict")
            || self.code.conflict.is_some()
            || (view.status == "invalid" && !self.code.dirty)
        {
            return;
        }
        let Some((directory, suggested)) = view.copy_destination() else {
            return;
        };
        let session = view.session_id.clone();
        let paths = cx.prompt_for_new_path(directory, Some(&suggested));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = paths.await {
                let _ = this.update(cx, |this, cx| {
                    if !this
                        .document
                        .view
                        .as_ref()
                        .is_some_and(|v| v.session_id == session)
                    {
                        return;
                    }
                    let Some(mut path) = path.to_str().map(str::to_owned) else {
                        return;
                    };
                    if !path.to_lowercase().ends_with(".oxi") {
                        path.push_str(".oxi");
                    }
                    this.after_code(DocumentOperation::SaveCopy { path }, cx);
                });
            }
        })
        .detach();
    }

    pub fn export_audio_action(
        &mut self,
        _: &ExportAudio,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.menu_command_available() && self.project.is_some() {
            self.open_export(cx);
            self.workspace_focus.focus(window, cx);
            cx.notify();
        }
    }

    pub fn undo_edit_action(&mut self, _: &UndoEdit, _: &mut Window, cx: &mut Context<Self>) {
        self.menu_document_operation(DocumentOperation::Undo, cx);
    }

    pub fn redo_edit_action(&mut self, _: &RedoEdit, _: &mut Window, cx: &mut Context<Self>) {
        self.menu_document_operation(DocumentOperation::Redo, cx);
    }

    pub fn palette_action(
        &mut self,
        _: &CommandPalette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_palette(window, cx);
    }

    pub fn loop_action(&mut self, _: &ToggleLoop, _: &mut Window, cx: &mut Context<Self>) {
        if self.menu_command_available() && self.project.is_some() {
            self.toggle_loop();
            cx.notify();
        }
    }
}
