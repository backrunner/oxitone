//! Argument parsing for `oxitone oxp <subcommand>`.

use std::path::PathBuf;

use oxitone_oxp::{Compression, OxpPackFormat, SolidWriteOptions};

#[derive(Debug)]
pub enum OxpSubcommand {
    Inspect {
        path: PathBuf,
    },
    Verify {
        path: PathBuf,
        expected_sha256: Option<String>,
    },
    Convert {
        input: PathBuf,
        output: PathBuf,
        format: OxpPackFormat,
    },
    List {
        project_root: PathBuf,
        global_only: bool,
    },
    Typegen {
        project_root: PathBuf,
        out_path: Option<PathBuf>,
    },
    Delegate(Vec<String>),
}

pub fn oxp_usage() -> String {
    [
        "Usage:",
        "  oxitone oxp inspect <plugin.oxp>",
        "  oxitone oxp verify <plugin.oxp> [--sha256 <hex>]",
        "  oxitone oxp convert <input.oxp> <output.oxp> --format solid|bundle [--compression deflate|store] [--align-4k|--no-align-4k]",
        "  oxitone oxp list [--project <dir>] [--global-only]",
        "  oxitone oxp login",
        "  oxitone oxp publish <plugin.oxp> --repository <owner/repo> [--license-file <LICENSE>] [--dry-run | --stage] [--provenance] [--out <directory>]",
        "  oxitone oxp install @scope/oxp-name@version [--global | --project <dir>] [--no-manifest]",
        "  oxitone oxp registry <directory> [--product-id <sku> --out <assets-dir> --signing-key-env <name>]",
        "  oxitone oxp configure [--registry <file|https-url> [--public-key <pem>]] [--mode off|check|apply] [--allow-verified <@scope/oxp-name> | --remove-verified <name>]",
        "  oxitone oxp configure --source <name> [--registry <https-url> --public-key <pem> --plugins <id,...> [--product-id <sku>] [--token-env <name>] [--license-id-env <name>]] [--mode off|check|apply]",
        "  oxitone oxp configure --remove-source <name>",
        "  oxitone oxp install <pluginId>@<version> --source <name> [--global | --project <dir>] [--no-manifest]",
        "  oxitone oxp scan [--project <dir> | --global] [--source <name> | --registry <file|https-url> [--public-key <pem>]]",
        "  oxitone oxp update [pluginId] [--project <dir> | --global] [--check] [--source <name> | --registry <file|https-url> [--public-key <pem>]]",
        "  oxitone oxp typegen [--project <dir>] [--out <file.d.ts>]",
        "  oxitone oxp <init|pack|install> [...]",
    ]
    .join("\n")
}

pub fn parse_args(args: &[String]) -> Result<OxpSubcommand, String> {
    let Some(sub) = args.first().map(String::as_str) else {
        return Err(oxp_usage());
    };
    let rest = &args[1..];
    match sub {
        "--help" | "-h" => Err(oxp_usage()),
        "inspect" => {
            if rest.len() != 1 || rest[0].starts_with('-') {
                return Err(oxp_usage());
            }
            Ok(OxpSubcommand::Inspect {
                path: PathBuf::from(&rest[0]),
            })
        }
        "verify" => {
            let target = rest.first().ok_or_else(oxp_usage)?;
            if target.starts_with('-') {
                return Err(oxp_usage());
            }
            let mut expected_sha256 = None;
            let mut i = 1usize;
            while i < rest.len() {
                if rest[i] == "--sha256" {
                    i += 1;
                    let val = rest.get(i).ok_or_else(oxp_usage)?;
                    expected_sha256 = Some(val.clone());
                } else {
                    return Err(oxp_usage());
                }
                i += 1;
            }
            Ok(OxpSubcommand::Verify {
                path: PathBuf::from(target),
                expected_sha256,
            })
        }
        "convert" => parse_convert(rest),
        "list" => parse_list(rest),
        "typegen" => parse_typegen(rest),
        "init" | "pack" | "login" | "publish" | "install" | "registry" | "configure" | "scan"
        | "update" => {
            let mut forwarded = Vec::with_capacity(args.len() + 1);
            forwarded.push("oxp".to_string());
            forwarded.extend(args.iter().cloned());
            Ok(OxpSubcommand::Delegate(forwarded))
        }
        _ => Err(oxp_usage()),
    }
}

fn parse_convert(rest: &[String]) -> Result<OxpSubcommand, String> {
    if rest.len() < 4 || rest[0].starts_with('-') || rest[1].starts_with('-') {
        return Err(oxp_usage());
    }
    let input = PathBuf::from(&rest[0]);
    let output = PathBuf::from(&rest[1]);
    let mut format: Option<&str> = None;
    let mut compression = Compression::DeflateRaw;
    let mut align_4k = true;
    let mut i = 2usize;
    while i < rest.len() {
        match rest[i].as_str() {
            "--format" => {
                i += 1;
                let v = rest.get(i).ok_or_else(oxp_usage)?.as_str();
                if v != "solid" && v != "bundle" {
                    return Err(oxp_usage());
                }
                format = Some(v);
            }
            "--compression" => {
                i += 1;
                let v = rest.get(i).ok_or_else(oxp_usage)?.as_str();
                compression = match v {
                    "deflate" => Compression::DeflateRaw,
                    "store" => Compression::Store,
                    _ => return Err(oxp_usage()),
                };
            }
            "--align-4k" => align_4k = true,
            "--no-align-4k" => align_4k = false,
            _ => return Err(oxp_usage()),
        }
        i += 1;
    }
    let pack_fmt = match format.ok_or_else(oxp_usage)? {
        "solid" => OxpPackFormat::Solid(SolidWriteOptions {
            compression,
            align_4k,
        }),
        "bundle" => OxpPackFormat::Bundle,
        _ => return Err(oxp_usage()),
    };
    Ok(OxpSubcommand::Convert {
        input,
        output,
        format: pack_fmt,
    })
}

fn parse_list(rest: &[String]) -> Result<OxpSubcommand, String> {
    let mut project_root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut global_only = false;
    let mut i = 0usize;
    while i < rest.len() {
        match rest[i].as_str() {
            "--project" => {
                i += 1;
                project_root = PathBuf::from(rest.get(i).ok_or_else(oxp_usage)?);
            }
            "--global-only" => global_only = true,
            _ => return Err(oxp_usage()),
        }
        i += 1;
    }
    Ok(OxpSubcommand::List {
        project_root,
        global_only,
    })
}

fn parse_typegen(rest: &[String]) -> Result<OxpSubcommand, String> {
    let mut project_root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut out_path = None;
    let mut i = 0usize;
    while i < rest.len() {
        match rest[i].as_str() {
            "--project" => {
                i += 1;
                project_root = PathBuf::from(rest.get(i).ok_or_else(oxp_usage)?);
            }
            "--out" | "-o" => {
                i += 1;
                out_path = Some(PathBuf::from(rest.get(i).ok_or_else(oxp_usage)?));
            }
            _ => return Err(oxp_usage()),
        }
        i += 1;
    }
    Ok(OxpSubcommand::Typegen {
        project_root,
        out_path,
    })
}
