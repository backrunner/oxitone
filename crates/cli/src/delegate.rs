//! Delegation bridge for TypeScript authoring & Source-DAW commands (`daw`, `preview`, `build`,
//! `inspect`, `soundpacks`, and OXP scaffolding commands that depend on the JS Document Service).

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use oxitone_core::{codes, OxitoneError};

/// Forward `args` to the `@oxitone/cli` JS Document Service entrypoint, inheriting stdio and
/// returning the child process's exit code.
pub fn run_ts_cli(args: &[String]) -> Result<ExitCode, OxitoneError> {
    let entry = locate_ts_cli_entry()?;
    let (runtime, prefix) = resolve_js_runtime()?;

    let mut cmd = Command::new(&runtime);
    cmd.args(prefix)
        .arg(&entry)
        .args(args)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());

    let status = cmd.status().map_err(|err| {
        OxitoneError::with_path(
            codes::ASSET_UNAVAILABLE,
            format!("failed to launch JS runtime {runtime:?} for TypeScript command: {err}"),
            entry.display().to_string(),
        )
    })?;

    let code = status.code().unwrap_or(1).clamp(0, 255) as u8;
    Ok(ExitCode::from(code))
}

fn locate_ts_cli_entry() -> Result<PathBuf, OxitoneError> {
    if let Ok(explicit) = std::env::var("OXITONE_TS_CLI") {
        let p = PathBuf::from(explicit);
        if p.is_file() {
            return Ok(p);
        }
    }

    let mut search_roots = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().skip(1).take(6) {
            search_roots.push(ancestor.to_path_buf());
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        for ancestor in cwd.ancestors().take(6) {
            search_roots.push(ancestor.to_path_buf());
        }
    }

    let rel_candidates = [
        "packages/cli/dist/index.js",
        "lib/node_modules/@oxitone/cli/dist/index.js",
        "libexec/oxitone/node_modules/@oxitone/cli/dist/index.js",
    ];
    for root in search_roots {
        for rel in rel_candidates {
            let candidate = root.join(rel);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }

    Err(OxitoneError::new(
        codes::ASSET_UNAVAILABLE,
        "unable to locate @oxitone/cli Document Service (packages/cli/dist/index.js); run `pnpm build` or set OXITONE_TS_CLI",
    ))
}

fn resolve_js_runtime() -> Result<(String, Vec<&'static str>), OxitoneError> {
    if let Ok(custom) = std::env::var("OXITONE_JS_RUNTIME") {
        if !custom.trim().is_empty() {
            return Ok((custom, Vec::new()));
        }
    }
    for (bin, prefix) in [
        ("node", Vec::new()),
        ("bun", vec!["run"]),
        ("deno", vec!["run", "--allow-all"]),
    ] {
        if command_exists(bin) {
            return Ok((bin.to_string(), prefix));
        }
    }
    Err(OxitoneError::new(
        codes::ASSET_UNAVAILABLE,
        "TypeScript Source-DAW commands require Node.js 24+, Bun, or Deno on PATH (or OXITONE_JS_RUNTIME)",
    ))
}

fn command_exists(name: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path_var).any(|dir| {
        let full = dir.join(name);
        is_executable_file(&full)
    })
}

fn is_executable_file(path: &Path) -> bool {
    path.is_file()
}
