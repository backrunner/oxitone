//! Native Rust CLI entrypoint (`oxitone`).
//!
//! Native Rust commands (`import`, `render`, `export-midi`, `doctor`, `oxp`) run directly
//! against `oxitone`, `oxitone-importers`, and `oxitone-oxp` with zero JavaScript startup.
//! TypeScript authoring and Source-DAW commands (`daw`, `preview`, `build`, `inspect`,
//! `soundpacks`) delegate cleanly to the `@oxitone/cli` Document Service.

mod args;
mod commands;
mod delegate;
mod update_notice;

use std::process::ExitCode;

use oxitone_core::OxitoneError;
use serde::Serialize;

use args::{CliAction, Command};

#[derive(Serialize)]
struct ErrorPayload<'a> {
    code: &'a str,
    message: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<ErrorDetails<'a>>,
}

#[derive(Serialize)]
struct ErrorDetails<'a> {
    path: &'a str,
}

fn main() -> ExitCode {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    match args::parse(&raw_args) {
        Ok(CliAction::PrintVersion) => {
            update_notice::maybe_print_cached_notice();
            println!("oxitone {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(CliAction::PrintHelp) => {
            update_notice::maybe_print_cached_notice();
            println!("{}", args::help_text());
            ExitCode::SUCCESS
        }
        Ok(CliAction::Run(cmd)) => match dispatch(cmd) {
            Ok(code) => code,
            Err(err) => {
                emit_error(&err);
                ExitCode::from(1)
            }
        },
        Err(usage_msg) => {
            eprintln!("{usage_msg}");
            ExitCode::from(2)
        }
    }
}

fn dispatch(cmd: Command) -> Result<ExitCode, OxitoneError> {
    match cmd {
        Command::Doctor { project } => commands::doctor::run(project.as_deref()),
        Command::Import(opts) => {
            commands::import_cmd::run(opts)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Render(opts) => {
            commands::render::run(opts)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::ExportMidi { input, output } => {
            commands::export_midi::run(&input, &output)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Oxp(sub) => commands::oxp_cmd::run(sub),
        Command::Delegate(forwarded_args) => delegate::run_ts_cli(&forwarded_args),
    }
}

fn emit_error(err: &OxitoneError) {
    let payload = ErrorPayload {
        code: err.code,
        message: &err.message,
        details: err.path.as_deref().map(|path| ErrorDetails { path }),
    };
    let text = serde_json::to_string(&payload).unwrap_or_else(|_| {
        format!(
            "{{\"code\":\"{}\",\"message\":\"error serialization failed\"}}",
            err.code
        )
    });
    eprintln!("{text}");
}
