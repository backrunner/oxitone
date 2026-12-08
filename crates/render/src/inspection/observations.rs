//! Compact factual reading for text/vision models. All level statements are computed from PCM.
use super::{
    io_error,
    measure::Measurement,
    score::Score,
    spectrum::column,
    timeline::{bar_at, Timeline},
    Selection,
};
use crate::RenderGraph;
use oxitone_core::{wire::ProjectSnapshot, OxitoneError};
use std::{collections::BTreeMap, fmt::Write, fs, path::Path};

fn db(value: Option<f64>) -> String {
    value
        .map(|v| format!("{v:.1} dBFS"))
        .unwrap_or_else(|| "digital silence".into())
}
fn label(name: Option<&str>, id: &str) -> String {
    name.filter(|name| *name != id)
        .map(|name| format!("{} ({id})", name.replace(['\r', '\n'], " ")))
        .unwrap_or_else(|| id.into())
}
pub(super) fn write(
    path: &Path,
    project: &ProjectSnapshot,
    graph: &RenderGraph,
    t: &Timeline,
    score: &Score,
    signals: &[Measurement],
    selection: &Selection,
    baseline_repeat: Option<&serde_json::Value>,
) -> Result<(), OxitoneError> {
    let mut out = format!(
        "# {}\n\nBars {}–{}, frames [{}, {}) at {} Hz. Scheduled note-ons in this window: {}.\n",
        project.name.as_deref().unwrap_or("Audio inspection"),
        t.bars[0],
        t.last_bar,
        t.start,
        t.end,
        t.rate,
        score.note_ons
    );
    match selection {
        Selection::Audition { track_ids } => {
            let _ = writeln!(
                out,
                "\nTrack audition with performance clips from {} through the project graph.",
                track_ids.join(", ")
            );
        }
        Selection::CompareWithout { track_ids } => {
            let _=writeln!(out,"\nA/B compares the original Master with a render excluding performance clips from {}.",track_ids.join(", "));
        }
        Selection::CompareBypass { instance_id } => {
            let _ = writeln!(
                out,
                "\nA/B compares the original Master with effect instance {instance_id} bypassed."
            );
        }
        Selection::Probe { channel_id, .. } => {
            let _=writeln!(out,"\nControlled instrument probe for {channel_id}. Each key starts on a fresh bar at 120 BPM and is held for 900 ms.");
        }
        Selection::Mix => {}
    }
    if let Some(baseline) = baseline_repeat {
        if baseline["identical"] == true {
            out.push_str("The two baseline Masters match sample for sample.\n");
        } else {
            let _=writeln!(out,"The unmodified Master also varied across runs, with a repeat difference of {} stereo RMS.",
            db(baseline["rmsDifferenceDbfs"].as_f64()));
        }
    }
    let names: BTreeMap<_, _> = project
        .channels
        .iter()
        .map(|c| (c.id.as_str(), label(c.name.as_deref(), &c.id)))
        .collect();
    let buses: BTreeMap<_, _> = project
        .mixer_channels
        .iter()
        .map(|b| (b.id.as_str(), b))
        .collect();
    out.push_str("\n## Performance in this window\n\n");
    if score.first_notes.is_empty() {
        out.push_str("No new scheduled notes. Held notes are indexed in events.ndjson.\n");
    }
    for ((track, channel), note) in score.first_notes.iter().take(24) {
        let name = names
            .get(channel.as_str())
            .map(String::as_str)
            .unwrap_or(channel);
        let bar = bar_at(&graph.plan, note.frame)?;
        let _=write!(out,"- {name}, track {track}. First note-on in this window at bar {bar}, frame {}, MIDI {}.",note.frame,note.pitch);
        if let Some(off) = note.off {
            let _ = write!(
                out,
                " Gate {:.3} s.",
                (off - note.frame) as f64 / f64::from(t.rate)
            );
        }
        out.push('\n');
    }
    out.push_str("\n## Measured outputs\n\n");
    for (i, m) in signals.iter().take(32).enumerate() {
        let strength = m.rms();
        let _ = writeln!(
            out,
            "- Signal {i}, {}. Stereo RMS {}.",
            m.name,
            db(strength)
        );
        if let Some(bus) = m.tap["busId"].as_str().and_then(|id| buses.get(id)) {
            if m.tap["stage"] == "masterSend" && strength.is_none() {
                let _ = writeln!(
                    out,
                    "  {} sent no signal directly to Master in this window.",
                    bus.name.as_deref().unwrap_or(&bus.id)
                );
            }
            for send in &bus.sends {
                let dest = buses
                    .get(send.destination_id.as_str())
                    .and_then(|b| b.name.as_deref())
                    .unwrap_or(&send.destination_id);
                let kind = if send.sidechain == Some(true) {
                    "sidechain"
                } else {
                    "audio"
                };
                let _ = writeln!(
                    out,
                    "  Configured {kind} send to {dest} at ratio {:.3}.",
                    send.ratio
                );
            }
        }
        if m.tap["stage"] != "instrument" {
            continue;
        }
        let channel = m.tap["channelId"].as_str().unwrap_or_default();
        let port = m.tap["port"].as_u64().unwrap_or(0);
        if let Some(src) = project.channels.iter().find(|c| c.id == channel) {
            let route = if port == 0 {
                Some(&src.mixer_channel_id)
            } else {
                src.output_routes
                    .as_ref()
                    .and_then(|r| r.get(&port.to_string()))
            };
            if let Some(bus) = route.and_then(|id| buses.get(id.as_str())) {
                let dest = bus.name.as_deref().unwrap_or(&bus.id);
                let _ = writeln!(
                    out,
                    "  {} output {port} feeds bus {dest}.",
                    src.name.as_deref().unwrap_or(&src.id)
                );
                if bus.master_send_ratio == Some(0.) {
                    let _ = writeln!(
                        out,
                        "  Bus {dest} is configured with zero direct send to Master."
                    );
                }
            }
        }
        let first = score
            .first_notes
            .iter()
            .filter(|((_, id), _)| id == channel)
            .map(|(_, n)| n)
            .min_by_key(|n| n.frame);
        let Some(note) = first else {
            continue;
        };
        // Quote actual column intervals. Long overview columns cannot resolve an envelope.
        let duration = t.end - t.start;
        if duration.div_ceil(t.columns as u64) > u64::from(t.rate) / 20 {
            continue;
        }
        let mut previous = None;
        let mut levels = Vec::new();
        for ms in [25, 250, 750] {
            let frame = note.frame + u64::from(t.rate) * ms / 1000;
            if frame >= note.off.unwrap_or(t.end) {
                break;
            }
            let idx = column(frame - t.start, duration, t.columns);
            if previous == Some(idx) {
                continue;
            }
            let edge = |index: usize| {
                t.start + (u128::from(duration) * index as u128).div_ceil(t.columns as u128) as u64
            };
            // A column across the onset or release would mix played and unplayed sound.
            if edge(idx) < note.frame || edge(idx + 1) > note.off.unwrap_or(t.end) {
                continue;
            }
            let _ = writeln!(
                out,
                "  At +{ms} ms from MIDI {}, whole port RMS {} (frames [{}, {})).",
                note.pitch,
                db(m.columns[idx].rms()),
                edge(idx),
                edge(idx + 1)
            );
            previous = Some(idx);
            if let Some(dbfs) = m.columns[idx].rms() {
                levels.push((ms, dbfs));
            }
        }
        if let (Some((first_ms, first_db)), Some((last_ms, last_db))) =
            (levels.first(), levels.last())
        {
            if first_ms != last_ms {
                let change = last_db - first_db;
                let direction = if change < 0. { "fell" } else { "rose" };
                let name = project
                    .channels
                    .iter()
                    .find(|c| c.id == channel)
                    .and_then(|c| c.name.as_deref())
                    .unwrap_or(channel);
                let _=writeln!(out,"  {name} port RMS {direction} {:.1} dB between +{first_ms} and +{last_ms} ms of this held note.",change.abs());
            }
        }
    }
    out.push_str("\nExact events, all routes and all time columns are in events.ndjson, catalog.json and measurements.json.\n");
    fs::write(path, out).map_err(io_error)
}
