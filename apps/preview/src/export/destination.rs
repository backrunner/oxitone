//! An .oxi workspace is temporary. Write user exports beside the document instead.
use crate::app::preview::Preview;
use gpui::Context;
use oxitone_render::OutputPolicy;
use std::{
    env,
    path::{Component, Path, PathBuf},
};

/// Keep readable names while dropping characters that could change the folder.
pub(super) fn safe_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | ' ' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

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
    let safe = safe_name(stem);
    let base = archive
        .and_then(Path::parent)
        .unwrap_or_else(|| Path::new(assets));
    match extension {
        Some(ext) => base.join(format!("{safe}.{ext}")),
        None => base.join(format!("{safe}-stems")),
    }
}

pub(super) fn check_output(
    path: &Path,
    working: Option<&Path>,
    policy: OutputPolicy,
) -> Result<(), String> {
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
    // Numbered output publishes a new entry and never follows an existing
    // filename, even if a dangling link already occupies that name.
    if policy == OutputPolicy::Replace {
        if let Ok(stat) = path.symlink_metadata() {
            if stat.is_symlink() {
                return Err("Choose a destination without a symbolic link.".into());
            }
            #[cfg(unix)]
            if stat.is_file() && std::os::unix::fs::MetadataExt::nlink(&stat) != 1 {
                return Err("Choose a file without hard links.".into());
            }
        }
    }
    if let Some(root) = working {
        let absolute = std::path::absolute(path).map_err(|err| err.to_string())?;
        if absolute.components().any(|c| c == Component::ParentDir) {
            return Err("Choose an absolute destination without '..'.".into());
        }
        let check = match policy {
            OutputPolicy::Replace => absolute.as_path(),
            OutputPolicy::Number => absolute.parent().unwrap_or(&absolute),
        };
        for ancestor in check.ancestors() {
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

    pub(super) fn choose_export_path(&mut self, cx: &mut Context<Self>) {
        let state = &mut self.document.export;
        if state.running {
            return;
        }
        state.commit_path_edit(cx);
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
                        // Replacement only follows an explicit save-panel confirmation
                        // for this exact file. A derived extension is a different target.
                        state.replace_target =
                            (state.single_file() && path.is_file()).then(|| path.clone());
                        if state.single_file() && path.extension().is_none() {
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
