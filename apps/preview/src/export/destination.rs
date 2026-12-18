//! An .oxi workspace is temporary. Write user exports beside the document instead.
use crate::app::preview::Preview;
use gpui::Context;
use oxitone_render::StemMode;
use std::{
    env,
    path::{Component, Path, PathBuf},
};

pub(super) fn default_path(
    archive: Option<&Path>,
    assets: &str,
    title: Option<&str>,
    extension: Option<&str>,
) -> PathBuf {
    let stem = archive
        .and_then(Path::file_stem)
        .and_then(|s| s.to_str())
        .or(title)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("mix");
    let safe: String = stem
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | ' ' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let base = archive
        .and_then(Path::parent)
        .unwrap_or_else(|| Path::new(assets));
    match extension {
        Some(ext) => base.join(format!("{safe}.{ext}")),
        None => base.join(format!("{safe}-stems")),
    }
}

pub(super) fn check_output(path: &Path, working: Option<&Path>) -> Result<(), String> {
    if path.as_os_str().is_empty() {
        return Err("Output path cannot be empty".into());
    }
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("oxi"))
        || path
            .file_name()
            .is_some_and(|part| part.eq_ignore_ascii_case(".oxi"))
    {
        return Err(
            "Choose an audio destination. The .oxi extension is reserved for projects.".into(),
        );
    }
    if path.symlink_metadata().is_ok_and(|stat| stat.is_symlink()) {
        return Err("Choose a destination without a symbolic link.".into());
    }
    if let Some(root) = working {
        let absolute = std::path::absolute(path).map_err(|err| err.to_string())?;
        if absolute.components().any(|c| c == Component::ParentDir) {
            return Err("Choose an absolute destination without '..'.".into());
        }
        for ancestor in absolute.ancestors() {
            match ancestor.canonicalize() {
                Ok(prefix) => {
                    if prefix.starts_with(root) {
                        return Err(
                            "Choose a destination outside the temporary .oxi working directory."
                                .into(),
                        );
                    }
                    break;
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error.to_string()),
            }
        }
    }
    Ok(())
}

impl Preview {
    pub(super) fn archive_location(&self) -> Option<(PathBuf, PathBuf)> {
        if let Some(view) = &self.document.view {
            return Some((
                view.archive_path.as_ref()?.into(),
                PathBuf::from(&view.project_root),
            ));
        }
        Some((
            env::var_os("OXITONE_PREVIEW_ARCHIVE")?.into(),
            env::var_os("OXITONE_PREVIEW_ARCHIVE_ROOT")?.into(),
        ))
    }

    pub fn open_export(&mut self) {
        let location = self.archive_location();
        self.document.export.open_for(
            self.project.as_deref(),
            location.as_ref().map(|(path, _)| path.as_path()),
        );
    }

    pub(super) fn choose_export_path(&mut self, cx: &mut Context<Self>) {
        let state = &mut self.document.export;
        if state.running {
            return;
        }
        state.editing_path = false;
        let current = Path::new(&state.output_path);
        let base = current
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let prompt = cx.prompt_for_new_path(base, current.file_name().and_then(|s| s.to_str()));
        cx.spawn(async move |this, cx| {
            let selection = prompt.await;
            let _ = this.update(cx, |this, cx| {
                let state = &mut this.document.export;
                if !state.open || state.running {
                    return;
                }
                match selection {
                    Ok(Ok(Some(mut path))) => {
                        if state.stems == StemMode::None && path.extension().is_none() {
                            path.set_extension(super::state::format_extension(state.format));
                        }
                        state.output_path = path.to_string_lossy().into_owned();
                        state.error = None;
                        state.report = None;
                    }
                    Ok(Err(error)) => state.error = Some(error.to_string()),
                    _ => {}
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
#[path = "../../tests/unit/export/destination.rs"]
mod tests;
