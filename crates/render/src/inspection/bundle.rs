use super::{
    analysis::{spectrum_axis, Analysis, EventLog, SignalData, SpectrogramDbfs},
    catalog::catalog,
    figure, io_error,
    measure::Measurement,
    score::Score,
    timeline::Timeline,
    InspectAudioOptions,
};
use crate::{ParameterEventInput, RenderGraph};
use oxitone_core::{
    wire::{encode_project_snapshot, ProjectSnapshot},
    OxitoneError,
};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

pub(super) struct Output {
    pub temp: tempfile::TempDir,
    destination: PathBuf,
}
fn write_json(path: PathBuf, data: &impl Serialize) -> Result<(), OxitoneError> {
    let mut output = BufWriter::new(fs::File::create(path).map_err(io_error)?);
    serde_json::to_writer(&mut output, data).map_err(io_error)?;
    output
        .write_all(b"\n")
        .and_then(|_| output.flush())
        .map_err(io_error)
}
impl Output {
    pub fn new(parent: &Path) -> Result<Self, OxitoneError> {
        fs::create_dir_all(parent).map_err(io_error)?;
        let parent = fs::canonicalize(parent).map_err(io_error)?;
        let temp = tempfile::Builder::new()
            .prefix(".inspection-")
            .tempdir_in(&parent)
            .map_err(io_error)?;
        let destination = parent.join(
            temp.path()
                .file_name()
                .unwrap()
                .to_string_lossy()
                .trim_start_matches('.'),
        );
        Ok(Self { temp, destination })
    }
    #[allow(clippy::too_many_arguments)]
    pub fn publish(
        self,
        source: &ProjectSnapshot,
        project: &ProjectSnapshot,
        options: &InspectAudioOptions,
        graph: &RenderGraph,
        content_end: u64,
        t: &Timeline,
        measurements: &[Measurement],
        score: &Score,
        events: &[ParameterEventInput],
        baseline_repeat: Option<Value>,
    ) -> Result<Value, OxitoneError> {
        let path = self.temp.path();
        let title = project.name.as_deref().unwrap_or("Audio inspection");
        let mut rows: Vec<_> = measurements.iter().collect();
        if rows.len() > 14 {
            rows[1..].sort_by(|a, b| {
                let loudest = |s: &Measurement| {
                    s.columns
                        .iter()
                        .filter_map(|v| v.rms())
                        .fold(f64::NEG_INFINITY, f64::max)
                };
                loudest(b).total_cmp(&loudest(a))
            });
            rows.truncate(14);
        }
        figure::draw(
            &path.join("overview.png"),
            title,
            &measurements[0],
            &rows,
            score,
            t,
            true,
            options.selection.caption(),
        )?;
        for (i, m) in measurements.iter().enumerate() {
            if m.spectrum.is_some() {
                figure::draw(
                    &path.join(format!("signal-{i}.png")),
                    &m.name,
                    m,
                    &[m],
                    score,
                    t,
                    false,
                    options.selection.caption(),
                )?;
            }
        }
        let catalog = catalog(project, graph, events);
        write_json(path.join("catalog.json"), &catalog)?;
        super::observations::write(
            &path.join("observations.md"),
            project,
            graph,
            t,
            score,
            measurements,
            &options.selection,
            baseline_repeat.as_ref(),
        )?;
        let regions = t.regions(graph.plan())?;
        let track_activity = score
            .tracks
            .iter()
            .map(|(id, track)| {
                json!({
                    "trackId":id, "noteOnCount":track.count, "columns":track.columns
                })
            })
            .collect::<Vec<_>>();
        let mut detail: Vec<_> = measurements.iter().map(|m| m.detail(t.rate)).collect();
        let hash = Sha256::digest(encode_project_snapshot(source)?.as_bytes());
        let signals = measurements
            .iter()
            .enumerate()
            .map(|(i, s)| s.summary(i))
            .collect::<Vec<_>>();
        let mut summary = json!({
            "formatVersion": 1, "projectId": source.id, "revision": source.revision.to_string(),
            "snapshotSha256": oxitone_core::digest::sha256_text(hash), "sampleRate": t.rate, "blockSize": graph.block_size,
            "seed": source.seed, "startFrame": t.start.to_string(), "endFrame": t.end.to_string(),
            "contentEndFrame": content_end.to_string(), "graphLatencyFrames": graph.graph_latency_frames().to_string(),
            "selection": options.selection, "regions": regions,
            "noteOnCount": score.note_ons, "baselineRepeat": baseline_repeat
        });
        let spectrum = spectrum_axis(t.rate);
        write_json(
            path.join("analysis.json"),
            &Analysis {
                format: "oxitone.audio-analysis",
                project_name: source.name.as_deref(),
                performance: &summary,
                catalog: &catalog,
                spectrum: &spectrum,
                column_edges_frames: t.column_edges(),
                track_activity: &track_activity,
                events: EventLog(path.join("events.ndjson")),
                signals: measurements
                    .iter()
                    .enumerate()
                    .map(|(i, m)| SignalData {
                        summary: &signals[i],
                        levels: &detail[i],
                        spectrogram_dbfs: m.spectrum.as_ref().map(SpectrogramDbfs),
                    })
                    .collect(),
            },
        )?;
        for (i, signal) in detail.iter_mut().enumerate() {
            signal["signalIndex"] = i.into();
        }
        write_json(
            path.join("measurements.json"),
            &json!({
                "formatVersion":1, "columns": t.columns, "regions": regions,
                "columnMapping":"floor((frame-startFrame)*columns/(endFrame-startFrame))",
                "spectrum": spectrum, "trackActivity": track_activity, "signals": detail
            }),
        )?;
        summary["directory"] = json!(self.destination);
        summary["report"] = "inspection.json".into();
        summary["analysis"] = "analysis.json".into();
        summary["overview"] = "overview.png".into();
        summary["observations"] = "observations.md".into();
        summary["catalog"] = "catalog.json".into();
        summary["events"] = "events.ndjson".into();
        summary["measurements"] = "measurements.json".into();
        summary["markers"] = catalog["markers"].clone();
        summary["signals"] = Value::Array(signals);
        write_json(path.join("inspection.json"), &summary)?;
        fs::rename(path, &self.destination).map_err(io_error)?;
        Ok(summary)
    }
}
