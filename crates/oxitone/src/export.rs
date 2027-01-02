//! Offline WAV rendering, SMF MIDI export, timing queries, and sample utilities.

use std::path::{Path, PathBuf};

use oxitone_core::beat::Beat;
use oxitone_core::wire::{self, check_snapshot_version, ProjectSnapshot};
use oxitone_core::{codes, OxitoneError};
pub use oxitone_graph::compile::{ProjectClock, TempoSpan};
use oxitone_render::midi::{export_midi, MidiExportError, MidiExportOptions, MidiExportResult};
use oxitone_render::{
    render_audio, RenderOptions, RenderPoint, RenderReport, SampleStore, StemMode,
};

use crate::engine::Engine;
use crate::project_file::{validate_local_path, LoadedProject};

/// Control-thread sample inspection, normalized caching, and Ogg Vorbis encoding.
pub mod samples {
    pub use oxitone_core::wire::{
        CacheSampleRequest, CachedSampleInfo, EncodeOggVorbisRequest, EncodedAudioInfo,
        InspectSampleRequest, SampleCacheEncoding, SampleChannelLayoutAction, SampleInfo,
        SampleProvenance,
    };
    #[cfg(feature = "ogg-encode")]
    pub use oxitone_samples::encode_ogg_vorbis;
    pub use oxitone_samples::{cache_sample, inspect_sample};
}

/// Resolve how many beats correspond to `duration_seconds` starting at `start_beat`.
pub fn resolve_beat_duration(
    snapshot: &ProjectSnapshot,
    start_beat: Beat,
    duration_seconds: f64,
) -> Result<Beat, OxitoneError> {
    check_snapshot_version(snapshot)?;
    oxitone_graph::compile::resolve_beat_duration(snapshot, start_beat, duration_seconds)
}

/// Elapsed seconds and tempo range between two Project beats.
pub fn resolve_tempo_span(
    snapshot: &ProjectSnapshot,
    start_beat: Beat,
    end_beat: Beat,
) -> Result<TempoSpan, OxitoneError> {
    check_snapshot_version(snapshot)?;
    oxitone_graph::compile::resolve_tempo_span(snapshot, start_beat, end_beat)
}

/// The effective clock of `snapshot`, baked once for many queries.
pub fn project_clock(snapshot: &ProjectSnapshot) -> Result<ProjectClock, OxitoneError> {
    check_snapshot_version(snapshot)?;
    ProjectClock::new(snapshot)
}

fn finite_db(value: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        -144.0
    }
}

/// Atomic file write via temp file + fsync + rename (`.agents/docs/06-format-and-export.md`).
fn write_file_atomic(path: &str, bytes: &[u8]) -> Result<(), OxitoneError> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};

    let dest = Path::new(path);
    validate_local_path(dest, "MIDI output path")?;
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let file_name = dest.file_name().and_then(|n| n.to_str()).ok_or_else(|| {
        OxitoneError::new(codes::INVALID_PROJECT, "MIDI output path must name a file")
    })?;
    static NEXT_TMP: AtomicU64 = AtomicU64::new(0);
    let seq = NEXT_TMP.fetch_add(1, Ordering::Relaxed);
    let tmp = parent.join(format!(
        ".{file_name}.oxitone-{}-{seq}.tmp",
        std::process::id()
    ));
    let result = (|| {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        std::fs::rename(&tmp, dest)?;
        if let Ok(dir) = std::fs::File::open(parent) {
            let _ = dir.sync_all();
        }
        Ok::<(), std::io::Error>(())
    })();
    result.map_err(|err| {
        let _ = std::fs::remove_file(&tmp);
        OxitoneError::with_path(
            codes::ASSET_UNAVAILABLE,
            format!("failed to write MIDI file: {err}"),
            path.to_string(),
        )
    })
}

impl Engine {
    /// Analyze a performance on an independent offline graph using this engine's registrations.
    #[cfg(not(target_family = "wasm"))]
    pub fn inspect_audio(
        &self,
        snapshot: &ProjectSnapshot,
        options: &crate::InspectAudioOptions,
    ) -> Result<serde_json::Value, OxitoneError> {
        check_snapshot_version(snapshot)?;
        validate_local_path(&options.path, "inspection output directory")?;
        if let Some(dir) = &options.asset_base_dir {
            validate_local_path(dir, "assetBaseDir")?;
        }
        let store = SampleStore::new(options.asset_base_dir.clone());
        oxitone_render::inspection::inspect_audio(
            snapshot,
            &self.plugins,
            &store,
            options,
            &self.events_at_rate(snapshot.sample_rate)?,
        )
    }

    /// Render `snapshot` offline using this engine's registered plugins and parameter events.
    pub fn render_audio(
        &self,
        snapshot: &ProjectSnapshot,
        options: &RenderOptions,
        asset_base_dir: Option<&Path>,
    ) -> Result<RenderReport, OxitoneError> {
        check_snapshot_version(snapshot)?;
        if let Some(dir) = asset_base_dir {
            if validate_local_path(dir, "assetBaseDir").is_err() {
                return Err(OxitoneError::with_path(
                    codes::INVALID_PROJECT,
                    "assetBaseDir must be a nonempty local path",
                    "assetBaseDir",
                ));
            }
        }
        let mut resolved = options.clone();
        if !self.load_builtins_enabled()
            && self.plugins.lookup("oxitone.limiter", "1.0.0").is_none()
        {
            resolved.master_limiter = false;
        }
        if resolved.parameter_events.is_empty() {
            resolved.parameter_events =
                self.events_at_rate(options.sample_rate.unwrap_or(snapshot.sample_rate))?;
        }
        let store = SampleStore::new(asset_base_dir.map(Path::to_path_buf));
        render_audio(snapshot, &self.plugins, &store, &resolved)
    }

    /// Render a [`LoadedProject`] offline using its verified `asset_base_dir`.
    pub fn render_audio_for_project(
        &self,
        project: &LoadedProject,
        options: &RenderOptions,
    ) -> Result<RenderReport, OxitoneError> {
        self.render_audio(&project.snapshot, options, Some(&project.asset_base_dir))
    }

    /// Render `snapshot` offline to WAV (or configured audio formats).
    pub fn render_wav(
        &self,
        snapshot: &ProjectSnapshot,
        options: &RenderOptions,
        asset_base_dir: Option<&Path>,
    ) -> Result<RenderReport, OxitoneError> {
        self.render_audio(snapshot, options, asset_base_dir)
    }

    /// Render a [`LoadedProject`] offline to WAV using its verified `asset_base_dir`.
    pub fn render_wav_for_project(
        &self,
        project: &LoadedProject,
        options: &RenderOptions,
    ) -> Result<RenderReport, OxitoneError> {
        self.render_audio_for_project(project, options)
    }

    /// Wire-typed multi-format render helper shared with N-API.
    pub fn render_audio_wire(
        &self,
        snapshot: &ProjectSnapshot,
        options: &wire::RenderOptions,
    ) -> Result<wire::RenderReport, OxitoneError> {
        let mut render_options = RenderOptions::new(PathBuf::from(&options.path));
        render_options.if_exists = options.if_exists.unwrap_or_default();
        render_options.start = options.start.as_ref().map(RenderPoint::from);
        render_options.end = options.end.as_ref().map(RenderPoint::from);
        render_options.sample_rate = options.sample_rate;
        render_options.block_size = options.block_size;
        render_options.tail_seconds = options.tail_seconds;
        render_options.respect_solo = options.respect_solo.unwrap_or(false);
        render_options.seed = options.seed;
        render_options.bit_depth = options.bit_depth.unwrap_or_default();
        render_options.dither = options.dither.unwrap_or_default();
        render_options.stems = match options.stems {
            Some(wire::StemMode::MixerChannels) => StemMode::MixerChannels,
            Some(wire::StemMode::Tracks) => StemMode::Tracks,
            Some(wire::StemMode::None) | None => StemMode::None,
        };
        render_options.track = options.track.clone();
        render_options.include_metronome = options.include_metronome.unwrap_or(false);
        render_options.format = options.format;
        render_options.formats = options.formats.clone().unwrap_or_default();
        render_options.bitrate_kbps = options.bitrate_kbps;
        render_options.quality = options.quality;
        render_options.compression_level = options.compression_level;
        render_options.resample_quality = options.resample_quality;

        let asset_base = options.asset_base_dir.as_deref().map(Path::new);
        let report = self.render_audio(snapshot, &render_options, asset_base)?;
        Ok(wire::RenderReport {
            files: report
                .files
                .iter()
                .map(|file| wire::RenderFileReport {
                    path: file.path.clone(),
                    format: file.format,
                    sample_rate: file.sample_rate,
                    bit_depth: file.bit_depth,
                    dither: file.dither,
                    flac_streamable_subset: file.flac_streamable_subset,
                    target_bitrate_kbps: file.target_bitrate_kbps,
                    stem: file.stem.clone(),
                    duration_seconds: file.duration_seconds,
                    peak_dbfs: finite_db(file.peak_dbfs),
                    true_peak_dbfs: finite_db(file.true_peak_dbfs),
                    integrated_lufs: finite_db(file.integrated_lufs),
                })
                .collect(),
            graph_latency_frames: report.graph_latency_frames,
        })
    }

    /// Wire-typed WAV/audio render helper shared with N-API.
    pub fn render_wav_wire(
        &self,
        snapshot: &ProjectSnapshot,
        options: &wire::RenderOptions,
    ) -> Result<wire::RenderReport, OxitoneError> {
        self.render_audio_wire(snapshot, options)
    }

    /// Export `snapshot` as SMF Type 1 MIDI; writes atomically if `options.path` is set.
    pub fn export_midi(
        &self,
        snapshot: &ProjectSnapshot,
        options: &MidiExportOptions,
    ) -> Result<MidiExportResult, MidiExportError> {
        check_snapshot_version(snapshot)?;
        let result = export_midi(snapshot, options)?;
        if let Some(path) = &options.path {
            write_file_atomic(path, &result.bytes)?;
        }
        Ok(result)
    }
}
