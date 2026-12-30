//! Default export names for portable folders and data-only snapshots.
use oxitone::wire::AudioExportFormat;
use std::path::{Path, PathBuf};

pub(super) fn destination(input: &Path, format: AudioExportFormat, stems: bool) -> PathBuf {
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
    let extension = if stems {
        "-stems"
    } else {
        match format {
            AudioExportFormat::Wav => ".wav",
            AudioExportFormat::Mp3 => ".mp3",
            AudioExportFormat::Ogg => ".ogg",
            AudioExportFormat::Flac => ".flac",
            AudioExportFormat::M4a => ".m4a",
            AudioExportFormat::Aac => ".aac",
        }
    };
    dir.join(format!("{name}{extension}"))
}
