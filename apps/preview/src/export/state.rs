//! State for the GPUI multi-format Audio Export dialog.
use crate::engine::model::ViewProject;
use oxitone_core::wire::{
    AllowPlugins, AudioExportFormat, RegisterOxpOptions, RegisterPluginOptions, ResampleQuality,
    TrackTap,
};
pub use oxitone_render::export::format_extension;
use oxitone_render::{BitDepth, DitherMode, OutputPolicy, RenderOptions, RenderReport, StemMode};
use std::path::{Path, PathBuf};

#[derive(Clone, Default)]
pub struct ExportSource {
    pub asset_base_dir: String,
    pub plugins: Vec<RegisterPluginOptions>,
    pub oxp_plugins: Vec<RegisterOxpOptions>,
    pub vst3_plugins: Vec<serde_json::Value>,
    pub allow_plugins: Option<AllowPlugins>,
    pub load_builtins: Option<bool>,
}

pub struct ExportUi {
    pub open: bool,
    pub(super) waiting_for_source: bool,
    pub format: AudioExportFormat,
    pub sample_rate: u32,
    wav_depth: BitDepth,
    flac_depth: BitDepth,
    pub dither: DitherMode,
    pub bitrate_kbps: u32,
    pub ogg_quality: f64,
    pub mp3_vbr: Option<u8>,
    pub compression_level: u8,
    pub resample_quality: ResampleQuality,
    pub stems: StemMode,
    /// One Track instead of the project. Its choices do not disturb the ones above.
    pub(super) track: Option<super::track::ExportTrack>,
    pub(super) tap: TrackTap,
    pub include_metronome: bool,
    pub output_path: String,
    pub(super) replace_target: Option<PathBuf>,
    pub(super) editor: Option<super::path_editor::PathEditor>,
    pub running: bool,
    pub error: Option<String>,
    pub report: Option<RenderReport>,
}

impl Default for ExportUi {
    fn default() -> Self {
        Self {
            open: false,
            waiting_for_source: false,
            format: AudioExportFormat::Wav,
            sample_rate: 48_000,
            wav_depth: BitDepth::Float32,
            flac_depth: BitDepth::Pcm24,
            dither: DitherMode::Tpdf,
            bitrate_kbps: 320,
            ogg_quality: 0.6,
            mp3_vbr: None,
            compression_level: 5,
            resample_quality: ResampleQuality::default(),
            stems: StemMode::None,
            track: None,
            tap: TrackTap::default(),
            include_metronome: false,
            output_path: "export.wav".into(),
            replace_target: None,
            editor: None,
            running: false,
            error: None,
            report: None,
        }
    }
}

pub fn format_label(format: AudioExportFormat) -> &'static str {
    match format {
        AudioExportFormat::Wav => "WAV",
        AudioExportFormat::Flac => "FLAC",
        AudioExportFormat::Mp3 => "MP3",
        AudioExportFormat::Ogg => "OGG",
        AudioExportFormat::M4a => "M4A",
        AudioExportFormat::Aac => "AAC",
    }
}

impl ExportUi {
    pub fn open_for(&mut self, project: Option<&ViewProject>, archive: Option<&Path>) {
        self.open = true;
        self.error = None;
        self.replace_target = None;
        self.report = None;
        self.finish_path_edit();
        if let Some(p) = project {
            self.sample_rate = p.snapshot.sample_rate;
            self.refresh_track(p);
            let path = super::destination::default_path(
                archive,
                &p.export_source.asset_base_dir,
                p.snapshot.name.as_deref(),
                self.single_file().then(|| format_extension(self.format)),
            );
            self.output_path = self.track_path(path).to_string_lossy().into_owned();
        }
    }

    pub fn bit_depth(&self) -> BitDepth {
        if self.format == AudioExportFormat::Flac {
            self.flac_depth
        } else {
            self.wav_depth
        }
    }

    pub fn set_bit_depth(&mut self, depth: BitDepth) {
        match self.format {
            AudioExportFormat::Wav => self.wav_depth = depth,
            AudioExportFormat::Flac if depth != BitDepth::Float32 => self.flac_depth = depth,
            _ => {}
        }
    }

    pub fn set_format(&mut self, format: AudioExportFormat) {
        if format == self.format {
            return;
        }
        self.finish_path_edit();
        self.format = format;
        self.error = None;
        self.report = None;
        self.replace_target = None;
        if self.single_file() {
            self.output_path = Path::new(&self.output_path)
                .with_extension(format_extension(format))
                .display()
                .to_string();
        }
    }

    pub fn set_stems(&mut self, stems: StemMode) {
        let was_master = self.stems == StemMode::None;
        self.finish_path_edit();
        self.stems = stems;
        self.replace_target = None;
        self.report = None;
        self.error = None;
        if was_master == (stems == StemMode::None) || self.output_path.is_empty() {
            return;
        }
        // Only remove our own suffix. Names such as "夜航.02" include meaningful dots.
        if was_master {
            let mut path = PathBuf::from(&self.output_path);
            if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case(format_extension(self.format)))
            {
                path.set_extension("");
            }
            self.output_path = format!("{}-stems", path.display());
        } else {
            let stem = self
                .output_path
                .strip_suffix("-stems")
                .unwrap_or(&self.output_path);
            self.output_path = format!("{stem}.{}", format_extension(self.format));
        }
    }

    pub fn to_render_options(&self) -> RenderOptions {
        let mut opts = RenderOptions::new(PathBuf::from(self.output_path.trim()));
        if self.single_file()
            && opts.path.file_name().is_some()
            && opts.path.extension().is_none()
            && !self.output_path.trim().ends_with(std::path::MAIN_SEPARATOR)
            && !opts
                .path
                .file_name()
                .is_some_and(|s| s.eq_ignore_ascii_case(".oxi"))
        {
            opts.path.set_extension(format_extension(self.format));
        }
        opts.if_exists = if self.replace_target.as_ref() == Some(&opts.path) && self.single_file() {
            OutputPolicy::Replace
        } else {
            OutputPolicy::Number
        };
        opts.sample_rate = Some(self.sample_rate);
        opts.bit_depth = self.bit_depth();
        opts.dither = self.dither;
        opts.track = self.mixdown();
        if opts.track.is_none() {
            opts.stems = self.stems;
            opts.include_metronome = self.include_metronome;
        }
        opts.format = Some(self.format);
        opts.resample_quality =
            (self.resample_quality != ResampleQuality::default()).then_some(self.resample_quality);
        match self.format {
            AudioExportFormat::Flac => opts.compression_level = Some(self.compression_level),
            AudioExportFormat::Ogg => opts.quality = Some(self.ogg_quality),
            AudioExportFormat::Mp3 => {
                if let Some(vbr) = self.mp3_vbr {
                    opts.quality = Some(f64::from(vbr));
                } else {
                    opts.bitrate_kbps = Some(self.bitrate_kbps);
                }
            }
            AudioExportFormat::M4a | AudioExportFormat::Aac => {
                opts.bitrate_kbps = Some(self.bitrate_kbps);
            }
            AudioExportFormat::Wav => {}
        }
        opts
    }
}

#[cfg(test)]
#[path = "../../tests/unit/export/state.rs"]
mod tests;
