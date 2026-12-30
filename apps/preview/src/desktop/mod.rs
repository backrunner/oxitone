//! Standalone macOS DAW. Each window retains the existing one-document service boundary.
pub(crate) mod actions;
mod history;
mod home;
mod navigation;
mod recent;
mod service;
mod template;
pub(crate) mod welcome;

use service::Service;
use std::{
    collections::VecDeque,
    io,
    path::{Path, PathBuf},
    sync::mpsc::{channel, Receiver, Sender},
};
pub(crate) use template::Template;

#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    Open,
    New,
    Folder,
    Demo,
}

pub struct Desktop {
    service: Service,
    incoming: Receiver<PathBuf>,
    queue: VecDeque<PathBuf>,
    pub recent: Vec<PathBuf>,
    pub requested: Option<PathBuf>,
    pub loading: Option<(Action, PathBuf)>,
    pub selection: Option<usize>,
    pub template: Template,
    pub error: Option<String>,
    active: Option<PathBuf>,
}

impl Desktop {
    pub fn new() -> io::Result<(Self, Sender<PathBuf>)> {
        let (sender, incoming) = channel();
        let service = Service::new()?;
        Ok((
            Self {
                service,
                incoming,
                queue: VecDeque::new(),
                requested: None,
                recent: vec![],
                loading: None,
                selection: None,
                template: Template::default(),
                error: None,
                active: None,
            },
            sender,
        ))
    }

    pub fn socket(&self) -> PathBuf {
        self.service.socket()
    }

    pub fn start(&mut self) {
        if std::env::var_os("OXITONE_PREVIEW_CAPTURE").is_none() {
            self.recent = recent::projects();
        }
    }

    pub fn select(&mut self, action: Action, path: PathBuf) {
        self.error = None;
        if self.requested.is_some() {
            return;
        }
        if self.active.as_ref() == Some(&path)
            || self.loading.as_ref().is_some_and(|(_, p)| *p == path)
        {
            return;
        }
        if self.active.is_some() || self.loading.is_some() {
            if let Err(error) = self.service.another(action, &path) {
                self.error = Some(error.to_string());
            }
        } else if action == Action::Open {
            self.requested = Some(path);
        } else {
            self.launch(action, path);
        }
    }

    pub fn trust(&mut self) {
        if let Some(path) = self.requested.take() {
            self.launch(Action::Open, path);
        }
    }

    fn launch(&mut self, action: Action, path: PathBuf) {
        match self.service.launch(action, &path, self.template) {
            Ok(()) => self.loading = Some((action, path)),
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn disconnected(&self) -> bool {
        self.active.is_some() && !self.service.running()
    }

    pub fn poll(&mut self, connected: bool) -> Option<String> {
        self.queue.extend(self.incoming.try_iter());
        if connected {
            if let Some((_, path)) = self.loading.take() {
                if std::env::var_os("OXITONE_PREVIEW_CAPTURE").is_none() {
                    recent::remember(&path);
                }
                self.template = Template::default();
                self.active = Some(path);
            }
        }
        if let Some(error) = self.service.failure() {
            self.loading = None;
            if connected {
                return Some(error);
            }
            self.error = Some(error);
        }
        if self.requested.is_none() {
            if let Some(path) = self.queue.pop_front() {
                self.select(Action::Open, path);
            }
        }
        if connected {
            self.error.take()
        } else {
            None
        }
    }
}

pub fn finder_document(value: &str) -> Option<PathBuf> {
    let url = url::Url::parse(value).ok()?;
    if url.scheme() != "file" || url.query().is_some() || url.fragment().is_some() {
        return None;
    }
    let path = url.to_file_path().ok()?;
    path.extension()?
        .eq_ignore_ascii_case("oxi")
        .then_some(path)
}

pub fn project_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
#[path = "../../tests/unit/desktop.rs"]
mod tests;
