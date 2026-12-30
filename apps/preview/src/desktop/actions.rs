//! Standalone file commands. Only an explicit trust click starts an existing project's service.
use super::Action;
use crate::{app::preview::Preview, engine::model::Diagnostic};
use gpui::{actions, Context, KeyDownEvent, PathPromptOptions, Window};
use std::path::PathBuf;

actions!(
    oxitone,
    [NewProject, NewFolder, NewDemo, OpenProject, RevealProject]
);

pub(super) fn destination(action: Action, mut path: PathBuf) -> Result<PathBuf, &'static str> {
    let archive = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("oxi"));
    if action == Action::Folder && archive {
        return Err("Use a name without .oxi for a TypeScript folder.");
    }
    if matches!(action, Action::New | Action::Demo) && !archive {
        path.as_mut_os_string().push(".oxi");
    }
    if action == Action::Open {
        if path.file_name().is_some_and(|name| name == "oxitone.json") {
            path.pop();
        } else if !(path.is_dir()
            || archive
            || (path.extension().is_some_and(|s| s == "ts" || s == "mts")
                && !path
                    .file_stem()
                    .is_some_and(|name| name.to_string_lossy().ends_with(".d"))))
        {
            return Err(
                "Choose an .oxi file, a project folder, oxitone.json or a TypeScript entry.",
            );
        }
    }
    Ok(path)
}

pub(super) fn dropped_project(paths: &[PathBuf]) -> Result<PathBuf, &'static str> {
    let [path] = paths else {
        return Err("Drop one project at a time.");
    };
    destination(Action::Open, path.clone())
}

impl Preview {
    pub fn poll_desktop(&mut self) {
        let Some(desktop) = &mut self.desktop else {
            return;
        };
        if let Some(message) = desktop.poll(self.document.view.is_some()) {
            if desktop.disconnected() {
                if let Some(view) = self.document.view.as_mut() {
                    view.saving = false;
                    view.status = "closed".into();
                }
                self.document.pending = None;
                self.close.cancel();
            }
            self.document.error = Some(Diagnostic {
                code: "DesktopProject".into(),
                message,
                path: None,
            });
        }
    }

    pub fn desktop_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let Some(desktop) = &mut self.desktop else {
            return false;
        };
        let key = &event.keystroke;
        let m = key.modifiers;
        if desktop.requested.is_some() && key.key == "escape" {
            desktop.requested = None;
            cx.notify();
            return true;
        }
        if m.platform && !m.alt && !m.control {
            let action = match (key.key.as_str(), m.shift) {
                ("o", false) => Some(Action::Open),
                ("n", true) => Some(Action::Folder),
                ("n", false) => Some(Action::New),
                _ => None,
            };
            if let Some(action) = action {
                if !event.is_held {
                    self.choose_project(action, cx);
                }
                return true;
            }
        }
        if self.document.view.is_none() && !m.platform {
            if let Some(action) = super::navigation::navigate(desktop, event, cx) {
                self.choose_project(action, cx);
            }
            return true;
        }
        false
    }

    pub fn open_project_action(&mut self, _: &OpenProject, _: &mut Window, cx: &mut Context<Self>) {
        self.choose_project(Action::Open, cx);
    }
    pub fn new_project_action(&mut self, _: &NewProject, _: &mut Window, cx: &mut Context<Self>) {
        self.choose_project(Action::New, cx);
    }
    pub fn new_folder_action(&mut self, _: &NewFolder, _: &mut Window, cx: &mut Context<Self>) {
        self.choose_project(Action::Folder, cx);
    }
    pub fn new_demo_action(&mut self, _: &NewDemo, _: &mut Window, cx: &mut Context<Self>) {
        self.choose_project(Action::Demo, cx);
    }
    pub fn reveal_project_action(
        &mut self,
        _: &RevealProject,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(view) = self.document.view.as_ref() {
            cx.reveal_path(view.durable_location());
        }
    }

    pub fn choose_project(&mut self, action: Action, cx: &mut Context<Self>) {
        if !self.menu_command_available()
            || !self
                .desktop
                .as_ref()
                .is_some_and(|s| s.requested.is_none() && s.loading.is_none())
        {
            return;
        }
        let home = std::env::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        let directory = home.join("Music");
        let directory = if directory.is_dir() { directory } else { home };
        let path: std::pin::Pin<
            Box<dyn std::future::Future<Output = gpui::Result<Option<PathBuf>>>>,
        > = if action == Action::Open {
            let paths = cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: true,
                multiple: false,
                prompt: Some("Open project".into()),
            });
            Box::pin(async move { Ok(paths.await??.and_then(|mut paths| paths.pop())) })
        } else {
            let name = match action {
                Action::Demo => "Glass Harbor.oxi",
                Action::Folder => "Untitled",
                _ => "Untitled.oxi",
            };
            let path = cx.prompt_for_new_path(&directory, Some(name));
            Box::pin(async move { path.await? })
        };
        cx.spawn(async move |this, cx| {
            let result = path.await;
            let _ = this.update(cx, |this, cx| {
                let Some(desktop) = &mut this.desktop else {
                    return;
                };
                match result {
                    Ok(None) => return,
                    Err(error) => desktop.error = Some(error.to_string()),
                    Ok(Some(path)) => match destination(action, path) {
                        Ok(path) => desktop.select(action, path),
                        Err(message) => desktop.error = Some(message.into()),
                    },
                }
                cx.notify();
            });
        })
        .detach();
    }
}
