//! CLI command definitions and argument parser matching the unified `oxitone` contract.

use std::path::PathBuf;

use crate::commands::import_cmd::ImportCommandArgs;
use crate::commands::oxp_cmd::OxpSubcommand;
use crate::commands::render::RenderCommandArgs;

/// Top-level parsed CLI outcome.
#[derive(Debug)]
pub enum CliAction {
    PrintVersion,
    PrintHelp,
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
    "Usage: oxitone [--version] | oxitone upgrade [--check] [--rollback] | oxitone project <check|upgrade> [path] | oxitone import [flp|auto] <input> -o <dir> [--format ts|snapshot|both] [--samples-dir <dir>] [--arrangement <idx|name>] [--keep-empty-mixer] [--no-verify] [--report <path>] [--force] | oxitone import --list-formats | oxitone inspect <project> <directory> [--help] | oxitone doctor [--project <path>] | oxitone oxp <init|pack|convert|inspect|verify|list|install|typegen> | oxitone soundpacks <list|install|verify> | oxitone <render|export-midi> <snapshot.json|project-directory> <output> [render options] | oxitone build <entry.ts> [-o project.mjs] [--watch] | oxitone <daw|preview> <entry.ts> [--no-watch] [--viewer path]"
}

pub fn help_text() -> &'static str {
    "Oxitone: --version · upgrade [--check] [--rollback] · project <check|upgrade> [path] · import [flp|auto] <input> -o <dir> · inspect <project> <directory> · oxp <init|pack|convert|inspect|verify|list|install|typegen> · daw <entry.ts> [--no-watch] [--viewer path] · build <entry.ts> [-o project.mjs] [--watch] · preview <entry.ts|project.mjs> [--no-watch] [--watch-path path] [--viewer path] · render <project> <audio> · export-midi <project> <mid> · soundpacks <list|install|verify> · doctor [--project <path>]"
}

pub fn parse(argv: &[String]) -> Result<CliAction, String> {
    let Some(command) = argv.first().map(String::as_str) else {
        return Err(usage_line().to_string());
    };
    match command {
        "--version" | "-v" => Ok(CliAction::PrintVersion),
        "--help" | "-h" => Ok(CliAction::PrintHelp),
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
        "daw" | "preview" | "build" | "inspect" | "soundpacks" | "upgrade" | "project" => {
            Ok(CliAction::Run(Command::Delegate(argv.to_vec())))
        }
        _ => Err(usage_line().to_string()),
    }
}
