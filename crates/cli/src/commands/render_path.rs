//! Default export names for portable folders and data-only snapshots.
use oxitone::wire::AudioExportFormat;
use std::path::{Path, PathBuf};

/// What the default name says about the render, before its extension.
pub(super) enum Take<'a> {
    Master,
    Stems,
    Track(&'a str),
}

pub(super) fn destination(input: &Path, format: AudioExportFormat, take: Take) -> PathBuf {
    let (dir, name) = if input.is_dir() {
        (input, "song")
    } else {
        let name = if input.ends_with("oxitone.project.json") {
            "song"
        } else {
            input.file_stem().and_then(|s| s.to_str()).unwrap_or("song")
        };
        (input.parent().unwrap_or(Path::new(".")), name)
    };
    let suffix = match take {
        Take::Stems => return dir.join(format!("{name}-stems")),
        Take::Track(wanted) => super::render_track::file_suffix(wanted),
        Take::Master => String::new(),
    };
    let extension = match format {
        AudioExportFormat::Wav => "wav",
        AudioExportFormat::Mp3 => "mp3",
        AudioExportFormat::Ogg => "ogg",
        AudioExportFormat::Flac => "flac",
        AudioExportFormat::M4a => "m4a",
        AudioExportFormat::Aac => "aac",
    };
    dir.join(format!("{name}{suffix}.{extension}"))
}
