//! State for the GPUI multi-format Audio Export dialog.
use crate::engine::model::ViewProject;
use gpui::KeyDownEvent;
use oxitone_core::wire::{AllowPlugins, AudioExportFormat, RegisterPluginOptions, ResampleQuality};
use oxitone_render::{BitDepth, DitherMode, RenderOptions, RenderReport, StemMode};
use std::path::PathBuf;

#[derive(Clone, Default)]
pub struct ExportSource {
    pub asset_base_dir: String,
    pub plugins: Vec<RegisterPluginOptions>,
    pub vst3_plugins: Vec<serde_json::Value>,
    pub allow_plugins: Option<AllowPlugins>,
}

pub struct ExportUi {
    pub open: bool,
    pub format: AudioExportFormat,
    pub sample_rate: u32,
    pub bit_depth: BitDepth,
    pub dither: DitherMode,
    pub bitrate_kbps: u32,
    pub ogg_quality: f64,
    pub mp3_vbr: Option<u8>,
    pub compression_level: u8,
    pub resample_quality: ResampleQuality,
    pub stems: StemMode,
    pub include_metronome: bool,
    pub output_path: String,
    pub editing_path: bool,
    pub running: bool,
    pub error: Option<String>,
    pub report: Option<RenderReport>,
}

impl Default for ExportUi {
    fn default() -> Self {
        Self {
            open: false,
            format: AudioExportFormat::Wav,
            sample_rate: 48_000,
            bit_depth: BitDepth::Float32,
            dither: DitherMode::Tpdf,
            bitrate_kbps: 320,
            ogg_quality: 0.6,
            mp3_vbr: None,
            compression_level: 5,
            resample_quality: ResampleQuality::Sinc256,
            stems: StemMode::None,
            include_metronome: false,
            output_path: "export.wav".into(),
            editing_path: false,
            running: false,
            error: None,
            report: None,
        }
    }
}

pub fn format_extension(format: AudioExportFormat) -> &'static str {
    match format {
        AudioExportFormat::Wav => "wav",
        AudioExportFormat::Flac => "flac",
        AudioExportFormat::Mp3 => "mp3",
        AudioExportFormat::Ogg => "ogg",
        AudioExportFormat::M4a => "m4a",
        AudioExportFormat::Aac => "aac",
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
    pub fn open_for(&mut self, project: Option<&ViewProject>) {
        self.open = true;
        self.error = None;
        self.editing_path = false;
        if let Some(p) = project {
            self.sample_rate = p.snapshot.sample_rate.max(8_000);
            let stem = p
                .snapshot
                .name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("mix");
            let safe: String = stem
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            let base = PathBuf::from(&p.export_source.asset_base_dir);
            let path = if self.stems == StemMode::None {
                base.join(format!("{safe}.{}", format_extension(self.format)))
            } else {
                base.join(format!("{safe}-stems"))
            };
            self.output_path = path.to_string_lossy().into_owned();
        }
    }

    pub fn set_format(&mut self, format: AudioExportFormat) {
        self.format = format;
        if format == AudioExportFormat::Flac && self.bit_depth == BitDepth::Float32 {
            self.bit_depth = BitDepth::Pcm24;
        }
        if self.stems == StemMode::None {
            let p = PathBuf::from(&self.output_path);
            self.output_path = p
                .with_extension(format_extension(format))
                .to_string_lossy()
                .into_owned();
        }
        self.error = None;
    }

    pub fn set_stems(&mut self, stems: StemMode) {
        self.stems = stems;
        let current = PathBuf::from(&self.output_path);
        if stems == StemMode::None {
            if current.extension().is_none() {
                self.output_path = current
                    .with_extension(format_extension(self.format))
                    .to_string_lossy()
                    .into_owned();
            }
        } else if current.extension().is_some() {
            self.output_path = current.with_extension("").to_string_lossy().into_owned();
        }
    }

    pub fn to_render_options(&self) -> RenderOptions {
        let mut opts = RenderOptions::new(PathBuf::from(self.output_path.trim()));
        opts.sample_rate = Some(self.sample_rate);
        opts.bit_depth = self.bit_depth;
        opts.dither = self.dither;
        opts.stems = self.stems;
        opts.include_metronome = self.include_metronome;
        opts.format = Some(self.format);
        opts.resample_quality = Some(self.resample_quality);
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

    pub fn handle_path_key(&mut self, event: &KeyDownEvent) -> bool {
        if !self.editing_path {
            return false;
        }
        let key = &event.keystroke;
        if key.key == "escape" || key.key == "enter" {
            self.editing_path = false;
            return true;
        }
        if key.key == "backspace" || key.key == "delete" {
            self.output_path.pop();
            return true;
        }
        if !key.modifiers.platform && !key.modifiers.control && !key.modifiers.alt {
            if let Some(ch) = key.key_char.as_deref() {
                self.output_path.push_str(ch);
            } else if key.key.len() == 1 {
                self.output_path.push_str(&key.key);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_switch_updates_extension_and_clamps_flac_float() {
        let mut ui = ExportUi::default();
        ui.output_path = "/tmp/song.wav".into();
        ui.bit_depth = BitDepth::Float32;
        ui.set_format(AudioExportFormat::Flac);
        assert_eq!(ui.output_path, "/tmp/song.flac");
        assert_eq!(ui.bit_depth, BitDepth::Pcm24);
        ui.set_format(AudioExportFormat::Ogg);
        assert_eq!(ui.output_path, "/tmp/song.ogg");
        ui.set_format(AudioExportFormat::Aac);
        assert_eq!(ui.output_path, "/tmp/song.aac");
    }
}
