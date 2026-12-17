//! Native Rust `oxitone import` command backed by `oxitone-importers`.

use std::path::PathBuf;

use oxitone_core::{codes, OxitoneError};
use oxitone_importers::{
    import_project, supported_formats, ArrangementSelector, ImportOptions, OutputFormat,
    PluginImportMode,
};

#[derive(Debug)]
pub enum ImportCommandArgs {
    ListFormats,
    Import(ImportOptions),
}

pub(crate) fn import_usage() -> String {
    [
        "Usage:",
        "  oxitone import --list-formats",
        "  oxitone import [flp|auto] <input> -o <output-dir> [--format ts|snapshot|both] [--plugins auto|portable-oxp] [--samples-dir <dir>] [--vst3-dir <dir>] [--arrangement <index|name>] [--keep-empty-mixer] [--no-verify] [--report <path>] [--force]",
    ]
    .join("\n")
}

pub fn parse_args(args: &[String]) -> Result<ImportCommandArgs, String> {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Err(import_usage());
    }
    if args.len() == 1 && args[0] == "--list-formats" {
        return Ok(ImportCommandArgs::ListFormats);
    }

    let mut pos = 0usize;
    let mut format: Option<String> = None;
    let known_ids: Vec<&'static str> = supported_formats()
        .into_iter()
        .map(|d| d.format_id)
        .collect();

    if let Some(first) = args.get(pos) {
        if first.eq_ignore_ascii_case("auto") {
            pos += 1;
        } else if known_ids.iter().any(|id| id.eq_ignore_ascii_case(first)) {
            format = Some(first.to_ascii_lowercase());
            pos += 1;
        }
    }

    let input_raw = args.get(pos).ok_or_else(import_usage)?;
    if input_raw.starts_with('-') {
        return Err(import_usage());
    }
    let input_path = PathBuf::from(input_raw);
    pos += 1;

    let mut output_dir: Option<PathBuf> = None;
    let mut output_format = OutputFormat::Ts;
    let mut plugin_mode = PluginImportMode::Auto;
    let mut sample_search_dirs = Vec::new();
    let mut vst3_search_dirs = Vec::new();
    let mut arrangement: Option<ArrangementSelector> = None;
    let mut keep_empty_mixer = false;
    let mut verify = true;
    let mut report_path: Option<PathBuf> = None;
    let mut force = false;

    while pos < args.len() {
        let flag = args[pos].as_str();
        match flag {
            "-o" | "--out" => {
                pos += 1;
                let val = take_value(args, pos, flag)?;
                output_dir = Some(PathBuf::from(val));
            }
            "--format" => {
                pos += 1;
                let val = take_value(args, pos, flag)?;
                output_format = match val.to_ascii_lowercase().as_str() {
                    "ts" => OutputFormat::Ts,
                    "snapshot" => OutputFormat::Snapshot,
                    "both" => OutputFormat::Both,
                    _ => {
                        return Err(format!(
                            "Unsupported --format {val:?}; expected ts|snapshot|both\n{}",
                            import_usage()
                        ))
                    }
                };
            }
            "--plugins" => {
                pos += 1;
                let val = take_value(args, pos, flag)?;
                plugin_mode = match val.to_ascii_lowercase().as_str() {
                    "auto" => PluginImportMode::Auto,
                    "portable-oxp" | "portableoxp" | "oxp" => PluginImportMode::PortableOxp,
                    _ => {
                        return Err(format!(
                            "Unsupported --plugins {val:?}; expected auto|portable-oxp\n{}",
                            import_usage()
                        ))
                    }
                };
            }
            "--samples-dir" => {
                pos += 1;
                let val = take_value(args, pos, flag)?;
                sample_search_dirs.push(PathBuf::from(val));
            }
            "--vst3-dir" => {
                pos += 1;
                let val = take_value(args, pos, flag)?;
                vst3_search_dirs.push(PathBuf::from(val));
            }
            "--arrangement" => {
                pos += 1;
                let val = take_value(args, pos, flag)?;
                arrangement = Some(match val.parse::<usize>() {
                    Ok(idx) => ArrangementSelector::Index(idx),
                    Err(_) => ArrangementSelector::Name(val.to_string()),
                });
            }
            "--keep-empty-mixer" => keep_empty_mixer = true,
            "--no-verify" => verify = false,
            "--verify" => verify = true,
            "--report" => {
                pos += 1;
                let val = take_value(args, pos, flag)?;
                report_path = Some(PathBuf::from(val));
            }
            "--force" => force = true,
            _ => return Err(format!("Unknown option {flag:?}\n{}", import_usage())),
        }
        pos += 1;
    }

    let output_dir =
        output_dir.ok_or_else(|| format!("Missing required -o/--out <dir>\n{}", import_usage()))?;
    Ok(ImportCommandArgs::Import(ImportOptions {
        format,
        input_path,
        output_dir,
        output_format,
        plugin_mode,
        sample_search_dirs,
        vst3_search_dirs,
        arrangement,
        keep_empty_mixer,
        verify,
        report_path,
        force,
    }))
}

fn take_value<'a>(args: &'a [String], idx: usize, flag: &str) -> Result<&'a str, String> {
    let val = args
        .get(idx)
        .ok_or_else(|| format!("Missing value for {flag}\n{}", import_usage()))?;
    if val.starts_with('-') {
        return Err(format!("Missing value for {flag}\n{}", import_usage()));
    }
    Ok(val.as_str())
}

pub fn run(args: ImportCommandArgs) -> Result<(), OxitoneError> {
    match args {
        ImportCommandArgs::ListFormats => {
            let formats = supported_formats();
            let text = serde_json::to_string_pretty(&serde_json::json!({ "formats": formats }))
                .map_err(|err| {
                    OxitoneError::new(
                        codes::INVALID_PROJECT,
                        format!("failed to serialize format list: {err}"),
                    )
                })?;
            println!("{text}");
            Ok(())
        }
        ImportCommandArgs::Import(options) => {
            let result = import_project(&options)?;
            let text = serde_json::to_string_pretty(&result).map_err(|err| {
                OxitoneError::new(
                    codes::INVALID_PROJECT,
                    format!("failed to serialize import result: {err}"),
                )
            })?;
            println!("{text}");
            Ok(())
        }
    }
}
