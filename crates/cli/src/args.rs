//! CLI command definitions and argument parser matching the unified `oxitone` contract.

use std::path::PathBuf;

use crate::commands::import_cmd::ImportCommandArgs;
use crate::commands::oxp_cmd::OxpSubcommand;
use crate::commands::render::RenderCommandArgs;

/// Top-level parsed CLI outcome.
#[derive(Debug)]
pub enum CliAction {
    PrintVersion,
    PrintHelp(String),
    Run(Command),
}

/// Dispatched CLI subcommand.
#[derive(Debug)]
pub enum Command {
    Doctor { project: Option<PathBuf> },
    Import(ImportCommandArgs),
    Render(RenderCommandArgs),
    ExportMidi { input: PathBuf, output: PathBuf },
    Oxp(OxpSubcommand),
    Delegate(Vec<String>),
}

pub fn usage_line() -> &'static str {
    "Usage: oxitone <command> [options]\nRun 'oxitone --help' to see commands."
}

fn help_text() -> &'static str {
    r#"Oxitone   •   TypeScript music production

Usage: oxitone <command> [options]

Start a song
  create [path]                Start a song with a guided setup or a path
  init [directory|song.oxi]    Initialize an empty folder or a single-file song
  daw <project>                Open the editor
  preview <project>            Watch a song without editing
  build <project> [-o file]    Bundle a song as an ES module

Import and export
  pack <dir> [-o song.oxi]     Compress a TypeScript project and its assets
  unpack <song.oxi> [-o dir]   Restore a project in a new directory
  import <input> -o <dir>      Import an FL Studio project or ZIP
  render [input] [audio]       Render offline to WAV or a chosen audio format
  export-midi <input> <mid>    Export a MIDI file
  inspect <input> <dir>        Analyze audio offline

Manage
  project check|upgrade        Check compatibility or upgrade a project
  oxp                          Scan, install, update, pack or verify plugins
  soundpacks                   List, install or verify sample packs
  doctor [--project path]      Check the installation
  upgrade [--check]            Check for or install an update
  -v, --version                Show the installed version

Guided setup
  oxitone create

Quick start
  oxitone create my-song
  cd my-song
  oxitone render
  oxitone daw ."#
}

pub fn parse(argv: &[String]) -> Result<CliAction, String> {
    let Some(command) = argv.first().map(String::as_str) else {
        return Ok(CliAction::PrintHelp(help_text().into()));
    };
    if matches!(command, "render" | "export-midi") {
        if let Some(output) = argv
            .get(2)
            .filter(|_| !argv[1].starts_with('-'))
            .filter(|s| !s.starts_with('-'))
        {
            if output.to_ascii_lowercase().ends_with(".oxi") {
                return Err("Choose an audio or MIDI destination. The .oxi extension is reserved for projects.".into());
            }
            if let Ok(info) = std::fs::symlink_metadata(output) {
                if info.is_symlink() {
                    return Err("Choose a destination without a symbolic link.".into());
                }
                #[cfg(unix)]
                if info.is_file() && std::os::unix::fs::MetadataExt::nlink(&info) != 1 {
                    return Err("Choose a regular output file without links.".into());
                }
            }
        }
        if let Some(input) = argv.get(1) {
            let extension = std::path::Path::new(input)
                .extension()
                .and_then(|s| s.to_str());
            if (matches!(extension, Some("ts" | "mts" | "js" | "mjs" | "tsx"))
                || extension.is_some_and(|ext| ext.eq_ignore_ascii_case("oxi")))
                && !input.starts_with('-')
                && !std::path::Path::new(input).is_dir()
            {
                return Ok(CliAction::Run(Command::Delegate(argv.to_vec())));
            }
        }
    }
    if argv.len() == 2 && matches!(argv[1].as_str(), "--help" | "-h") {
        let help = match command {
            "import" => Some(crate::commands::import_cmd::import_usage()),
            "render" => Some(crate::commands::render::render_usage().into()),
            "export-midi" => Some(
                "Usage: oxitone export-midi <entry.ts|song.oxi|snapshot.json|portable-dir> <output.mid>"
                    .into(),
            ),
            "doctor" => Some("Usage: oxitone doctor [--project path]".into()),
            "oxp" => Some(crate::commands::oxp_args::oxp_usage()),
            _ => None,
        };
        if let Some(text) = help {
            return Ok(CliAction::PrintHelp(text));
        }
    }
    match command {
        "--version" | "-v" => Ok(CliAction::PrintVersion),
        "--help" | "-h" => Ok(CliAction::PrintHelp(help_text().into())),
        "doctor" => {
            let project = match &argv[1..] {
                [] => None,
                [path] if !path.starts_with('-') => Some(PathBuf::from(path)),
                [flag, path] if flag == "--project" && !path.starts_with('-') => {
                    Some(PathBuf::from(path))
                }
                _ => return Err(usage_line().to_string()),
            };
            Ok(CliAction::Run(Command::Doctor { project }))
        }
        "import" => {
            let parsed = crate::commands::import_cmd::parse_args(&argv[1..])?;
            Ok(CliAction::Run(Command::Import(parsed)))
        }
        "render" => {
            if argv.get(1).is_none_or(|arg| arg.starts_with('-'))
                && std::fs::symlink_metadata("oxitone.project.json")
                    .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
                && std::path::Path::new("oxitone.json").is_file()
            {
                return Ok(CliAction::Run(Command::Delegate(argv.to_vec())));
            }
            let parsed = crate::commands::render::parse_args(&argv[1..])?;
            Ok(CliAction::Run(Command::Render(parsed)))
        }
        "export-midi" => {
            if argv.len() != 3 || argv[1].starts_with('-') || argv[2].starts_with('-') {
                return Err(usage_line().to_string());
            }
            Ok(CliAction::Run(Command::ExportMidi {
                input: PathBuf::from(&argv[1]),
                output: PathBuf::from(&argv[2]),
            }))
        }
        "oxp" => {
            let sub = crate::commands::oxp_cmd::parse_args(&argv[1..])?;
            Ok(CliAction::Run(Command::Oxp(sub)))
        }
        "create" | "init" | "pack" | "unpack" | "daw" | "preview" | "build" | "inspect"
        | "soundpacks" | "upgrade" | "project" => {
            Ok(CliAction::Run(Command::Delegate(argv.to_vec())))
        }
        _ => Err(format!(
            "Unknown command {command:?}. Run 'oxitone --help'."
        )),
    }
}
