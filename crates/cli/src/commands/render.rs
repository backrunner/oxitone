//! Native Rust `oxitone render [snapshot|project-dir] [output] [options]` command.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use oxitone::wire::{
    AudioExportFormat, BitDepth, Dither, RenderOptions, ResampleQuality, StemMode, TrackMixdown,
    TrackTap,
};
use oxitone::{Engine, LoadedProject};
use oxitone_core::{codes, OxitoneError};

use super::render_path::{destination, Take};

#[derive(Debug)]
pub struct RenderCommandArgs {
    pub input: PathBuf,
    pub options: RenderOptions,
}

pub(crate) fn render_usage() -> &'static str {
    "Usage: oxitone render [entry.ts|song.oxi|snapshot.json|portable-dir] [audio]
  Default: offline WAV. Omit input in a trusted project to use its entry.
  Existing default outputs are kept. Name an output explicitly to replace it.
  --format wav|flac|mp3|ogg|m4a|aac   --sample-rate Hz   --bit-depth 16|24|float32
  --dither tpdf|none   --bitrate-kbps N   --quality N   --compression-level N
  --resample-quality 64-sinc|256-sinc|512-sinc (default 256-sinc)   --tail-seconds N
  --stems none|mixer-channels|tracks   --metronome
  --track name|id   Mix down one track   --tap mixer-input|master (default mixer-input)"
}

pub fn parse_args(args: &[String]) -> Result<RenderCommandArgs, String> {
    let (input, mut i) = match args.first() {
        Some(source) if !source.starts_with('-') => (PathBuf::from(source), 1),
        _ if Path::new("oxitone.project.json").is_file() => (PathBuf::from("."), 0),
        _ => return Err(format!("No project in this folder. Run oxitone render inside a trusted project or name an entry, .oxi or snapshot.\n{}", render_usage())),
    };
    if input.is_dir()
        && !input.join("oxitone.project.json").exists()
        && input.join("oxitone.json").exists()
    {
        return Err("This is a source project. From a trusted folder run oxitone render with no arguments, or name the entry file.".into());
    }
    let output = args.get(i).filter(|s| !s.starts_with('-'));
    if output.is_some() {
        i += 1;
    }
    let inferred = output.and_then(|p| infer_format_from_output(p));

    let mut options = RenderOptions {
        path: output.cloned().unwrap_or_default(),
        if_exists: output.is_none().then_some(oxitone::OutputPolicy::Number),
        asset_base_dir: None,
        start: None,
        end: None,
        sample_rate: None,
        block_size: None,
        tail_seconds: None,
        respect_solo: None,
        seed: None,
        bit_depth: None,
        dither: None,
        stems: None,
        track: None,
        include_metronome: None,
        format: inferred,
        formats: None,
        bitrate_kbps: None,
        quality: None,
        compression_level: None,
        resample_quality: None,
    };

    let mut track: Option<&str> = None;
    let mut tap = None;
    while i < args.len() {
        let flag = args[i].as_str();
        match flag {
            "--format" => {
                i += 1;
                let v = take_val(args, i, flag)?;
                options.format = Some(parse_format(v)?);
            }
            "--sample-rate" => {
                i += 1;
                options.sample_rate = Some(parse_u32(take_val(args, i, flag)?, flag)?);
            }
            "--bit-depth" => {
                i += 1;
                let v = take_val(args, i, flag)?;
                options.bit_depth = Some(match v {
                    "16" => BitDepth::Pcm16,
                    "24" => BitDepth::Pcm24,
                    "float32" => BitDepth::Float32,
                    _ => return Err(format!("Invalid --bit-depth {v:?}; expected 16|24|float32")),
                });
            }
            "--dither" => {
                i += 1;
                let v = take_val(args, i, flag)?;
                options.dither = Some(match v {
                    "tpdf" => Dither::Tpdf,
                    "none" => Dither::None,
                    _ => return Err(format!("Invalid --dither {v:?}; expected tpdf|none")),
                });
            }
            "--bitrate-kbps" => {
                i += 1;
                options.bitrate_kbps = Some(parse_u32(take_val(args, i, flag)?, flag)?);
            }
            "--quality" => {
                i += 1;
                options.quality = Some(parse_f64(take_val(args, i, flag)?, flag)?);
            }
            "--compression-level" => {
                i += 1;
                let raw = parse_u32(take_val(args, i, flag)?, flag)?;
                options.compression_level = Some(
                    u8::try_from(raw)
                        .map_err(|_| format!("Invalid --compression-level {raw}: out of range"))?,
                );
            }
            "--resample-quality" => {
                i += 1;
                let v = take_val(args, i, flag)?;
                options.resample_quality = Some(match v {
                    "64-sinc" => ResampleQuality::Sinc64,
                    "256-sinc" => ResampleQuality::Sinc256,
                    "512-sinc" => ResampleQuality::Sinc512,
                    _ => {
                        return Err(format!(
                            "Invalid --resample-quality {v:?}; expected 64-sinc|256-sinc|512-sinc"
                        ))
                    }
                });
            }
            "--stems" => {
                i += 1;
                let v = take_val(args, i, flag)?;
                options.stems = Some(match v {
                    "none" => StemMode::None,
                    "mixer-channels" => StemMode::MixerChannels,
                    "tracks" => StemMode::Tracks,
                    _ => {
                        return Err(format!(
                            "Invalid --stems {v:?}; expected none|mixer-channels|tracks"
                        ))
                    }
                });
            }
            "--track" => {
                i += 1;
                track = Some(take_val(args, i, flag)?);
            }
            "--tap" => {
                i += 1;
                let v = take_val(args, i, flag)?;
                tap = Some(match v {
                    "mixer-input" => TrackTap::MixerInput,
                    "master" => TrackTap::Master,
                    _ => return Err(format!("Invalid --tap {v:?}; expected mixer-input|master")),
                });
            }
            "--tail-seconds" => {
                i += 1;
                options.tail_seconds = Some(parse_f64(take_val(args, i, flag)?, flag)?);
            }
            "--metronome" => {
                options.include_metronome = Some(true);
            }
            _ => {
                return Err(format!(
                    "Unknown render option {flag:?}\n{}",
                    render_usage()
                ))
            }
        }
        i += 1;
    }

    let stems = !matches!(options.stems, None | Some(StemMode::None));
    if track.is_some() && stems {
        return Err("--track writes one file and cannot be combined with --stems".into());
    }
    if tap.is_some() && track.is_none() {
        return Err("--tap needs --track".into());
    }
    // A name is resolved to its ID once the project is loaded.
    options.track = track.map(|wanted| TrackMixdown {
        id: wanted.to_owned(),
        tap,
    });
    if let Some(path) = output {
        if path.is_empty()
            || (!stems && Path::new(path).extension().is_some() && inferred.is_none())
        {
            return Err(format!("Choose a supported audio extension for {path:?}"));
        }
    } else {
        options.path = destination(
            &input,
            options.format.unwrap_or(AudioExportFormat::Wav),
            match track {
                _ if stems => Take::Stems,
                Some(wanted) => Take::Track(wanted),
                None => Take::Master,
            },
        )
        .display()
        .to_string();
    }
    Ok(RenderCommandArgs { input, options })
}

pub fn load_project_input(input: &Path) -> Result<LoadedProject, OxitoneError> {
    if input.is_dir() || input.file_name() == Some(OsStr::new("oxitone.project.json")) {
        LoadedProject::open(input)
    } else {
        LoadedProject::from_snapshot_file(input)
    }
}

pub fn run(mut args: RenderCommandArgs) -> Result<(), OxitoneError> {
    let loaded = load_project_input(&args.input)?;
    args.options.asset_base_dir = Some(loaded.asset_base_dir.display().to_string());
    if let Some(track) = &mut args.options.track {
        track.id = super::render_track::find(&loaded.snapshot.tracks, &track.id)?;
    }
    let engine = Engine::new(None)?;
    let report = engine.render_audio_wire(&loaded.snapshot, &args.options)?;
    let text = serde_json::to_string_pretty(&report).map_err(|err| {
        OxitoneError::new(
            codes::INVALID_PROJECT,
            format!("failed to serialize render report: {err}"),
        )
    })?;
    println!("{text}");
    Ok(())
}

fn infer_format_from_output(output: &str) -> Option<AudioExportFormat> {
    let ext = Path::new(output)
        .extension()?
        .to_str()?
        .to_ascii_lowercase();
    parse_format(&ext).ok()
}

fn parse_format(raw: &str) -> Result<AudioExportFormat, String> {
    match raw.to_ascii_lowercase().as_str() {
        "wav" => Ok(AudioExportFormat::Wav),
        "flac" => Ok(AudioExportFormat::Flac),
        "mp3" => Ok(AudioExportFormat::Mp3),
        "ogg" => Ok(AudioExportFormat::Ogg),
        "m4a" => Ok(AudioExportFormat::M4a),
        "aac" => Ok(AudioExportFormat::Aac),
        _ => Err(format!("Unsupported audio format {raw:?}")),
    }
}

fn take_val<'a>(args: &'a [String], idx: usize, flag: &str) -> Result<&'a str, String> {
    let val = args
        .get(idx)
        .ok_or_else(|| format!("Missing value for {flag}"))?;
    if val.starts_with('-') {
        return Err(format!("Missing value for {flag}"));
    }
    Ok(val.as_str())
}

fn parse_u32(raw: &str, flag: &str) -> Result<u32, String> {
    raw.parse::<u32>()
        .map_err(|_| format!("Invalid integer for {flag}: {raw}"))
}

fn parse_f64(raw: &str, flag: &str) -> Result<f64, String> {
    let n = raw
        .parse::<f64>()
        .map_err(|_| format!("Invalid number for {flag}: {raw}"))?;
    if !n.is_finite() {
        return Err(format!("Non-finite number for {flag}: {raw}"));
    }
    Ok(n)
}
