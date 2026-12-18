//! Locate the packaged runtime relative to this Mach-O, never in the project or shell PATH.
use super::Action;
use std::{
    env, fs, io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};
use tempfile::TempDir;

pub struct Service {
    contents: PathBuf,
    ipc: TempDir,
    process: Option<Child>,
}

impl Service {
    pub fn new() -> io::Result<Self> {
        let exe = env::current_exe()?;
        let contents = exe
            .parent()
            .and_then(Path::parent)
            .filter(|path| path.join("Resources/cli/dist/preview/desktop.js").is_file())
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::NotFound,
                "Launch with oxitone preview <entry.ts> or build Oxitone.app with pnpm build:daw")
            })?;
        let ipc = tempfile::Builder::new()
            .prefix("oxitone-daw-")
            .tempdir_in("/tmp")?;
        fs::set_permissions(ipc.path(), fs::Permissions::from_mode(0o700))?;
        Ok(Self {
            contents: contents.into(),
            ipc,
            process: None,
        })
    }

    pub fn socket(&self) -> PathBuf {
        self.ipc.path().join("ipc")
    }

    pub fn launch(&mut self, action: Action, path: &Path) -> io::Result<()> {
        let resources = self.contents.join("Resources");
        let helpers = self.contents.join("Helpers");
        let path_env = env::var_os("PATH").unwrap_or_default();
        let search =
            env::join_paths(std::iter::once(helpers.clone()).chain(env::split_paths(&path_env)))
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
        let child = Command::new(helpers.join("node"))
            .arg(resources.join("cli/dist/preview/desktop.js"))
            .arg(self.socket())
            .arg(match action {
                Action::Open => "open",
                Action::Demo => "demo",
                Action::Folder | Action::New => "create",
            })
            .arg(path)
            .env("PATH", search)
            .env_remove("NODE_OPTIONS")
            .env_remove("NODE_PATH")
            .env("OXITONE_NATIVE_PATH", resources.join("oxitone-native.node"))
            .env("OXITONE_VST3_HOST_PATH", helpers.join("oxitone-vst3-host"))
            .env("OXITONE_NO_UPDATE_CHECK", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()?;
        self.process = Some(child);
        Ok(())
    }

    pub fn running(&self) -> bool {
        self.process.is_some()
    }

    pub fn failure(&mut self) -> Option<String> {
        let status = match self.process.as_mut()?.try_wait() {
            Ok(Some(status)) => status.to_string(),
            Ok(None) => return None,
            Err(error) => error.to_string(),
        };
        self.process = None;
        let path = self.ipc.path().join("error");
        let message = fs::read_to_string(&path).unwrap_or_else(|_| {
            format!("Document Service stopped ({status}). Reopen the project.")
        });
        let _ = fs::remove_file(path);
        Some(message)
    }

    // A separate app instance keeps each transport, close review, and draft independent.
    pub fn another(&self, action: Action, path: &Path) -> io::Result<()> {
        let mut child = Command::new(env::current_exe()?)
            .arg(match action {
                Action::Open => "--open",
                Action::Demo => "--demo",
                Action::Folder | Action::New => "--create",
            })
            .arg(path)
            .stdin(Stdio::null())
            .spawn()?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        if let Some(mut child) = self.process.take() {
            // EOF asks Node to close the project and release the temporary source directory.
            drop(child.stdin.take());
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
    }
}
