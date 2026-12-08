//! Thin N-API wrappers for offline WAV rendering and SMF MIDI export.

use std::panic::{catch_unwind, AssertUnwindSafe};

use napi::{Error, Status};
use napi_derive::napi;
use oxitone::wire::{self, decode_project_snapshot};
use oxitone::{codes, MidiExportError, MidiExportOptions, OxitoneError};

use super::{get_engine, guarded, internal_fault, to_napi_error, with_engine};

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

#[napi(js_name = "inspectAudio")]
pub fn inspect_audio(
    engine_id: String,
    snapshot_json: String,
    options_json: String,
) -> napi::Result<String> {
    guarded(|| {
        let snapshot = decode_project_snapshot(&snapshot_json)?;
        let options = serde_json::from_str(&options_json).map_err(|e| {
            OxitoneError::new(
                codes::INVALID_PROJECT,
                format!("invalid audio inspection options: {e}"),
            )
        })?;
        with_engine(&engine_id, |engine| {
            engine.inspect_audio(&snapshot, &options)
        })
        .map(|report| report.to_string())
    })
}

fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(BASE64[(n >> 18) as usize & 0x3F] as char);
        out.push(BASE64[(n >> 12) as usize & 0x3F] as char);
        out.push(if chunk.len() > 1 {
            BASE64[(n >> 6) as usize & 0x3F] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            BASE64[n as usize & 0x3F] as char
        } else {
            '='
        });
    }
    out
}

fn midi_export_fault(err: MidiExportError) -> Error {
    if err.unassigned_track_ids.is_empty() {
        return to_napi_error(&err.error);
    }
    let wire = serde_json::json!({
        "code": err.error.code,
        "message": err.error.message,
        "path": err.error.path,
        "details": { "unassignedTrackIds": err.unassigned_track_ids },
    });
    Error::new(Status::GenericFailure, wire.to_string())
}

#[napi(js_name = "exportMidi")]
pub fn export_midi(
    engine_id: String,
    snapshot_json: String,
    options_json: Option<String>,
) -> napi::Result<String> {
    match catch_unwind(AssertUnwindSafe(|| {
        let snapshot = decode_project_snapshot(&snapshot_json).map_err(|e| to_napi_error(&e))?;
        let options = match options_json {
            Some(json) => serde_json::from_str::<MidiExportOptions>(&json).map_err(|e| {
                to_napi_error(&OxitoneError::new(
                    codes::INVALID_PROJECT,
                    format!("invalid MIDI export options: {e}"),
                ))
            })?,
            None => MidiExportOptions::default(),
        };
        let handle = get_engine(&engine_id).map_err(|e| to_napi_error(&e))?;
        let result = {
            let engine = handle.lock().unwrap_or_else(|e| e.into_inner());
            engine
                .export_midi(&snapshot, &options)
                .map_err(midi_export_fault)?
        };
        let mut response = serde_json::json!({ "diagnostics": result.diagnostics });
        if let Some(path) = &options.path {
            response["path"] = serde_json::json!(path);
            response["bytes"] = serde_json::json!(result.bytes.len());
        } else {
            response["bytesBase64"] = serde_json::json!(base64_encode(&result.bytes));
        }
        Ok(response.to_string())
    })) {
        Ok(result) => result,
        Err(_) => Err(internal_fault("internal native panic")),
    }
}

fn run_render_wire(
    engine_id: String,
    snapshot_json: String,
    options_json: String,
    audio_mode: bool,
) -> napi::Result<String> {
    guarded(|| {
        let snapshot = decode_project_snapshot(&snapshot_json)?;
        let options: wire::RenderOptions = serde_json::from_str(&options_json).map_err(|e| {
            OxitoneError::new(
                codes::INVALID_PROJECT,
                format!("invalid render options: {e}"),
            )
        })?;
        let wire_report = with_engine(&engine_id, |engine| {
            if audio_mode {
                engine.render_audio_wire(&snapshot, &options)
            } else {
                engine.render_wav_wire(&snapshot, &options)
            }
        })?;
        serde_json::to_string(&wire_report).map_err(|e| {
            OxitoneError::new(codes::REALTIME_FAULT, format!("report serialization: {e}"))
        })
    })
}

#[napi(js_name = "renderWav")]
pub fn render_wav_command(
    engine_id: String,
    snapshot_json: String,
    options_json: String,
) -> napi::Result<String> {
    run_render_wire(engine_id, snapshot_json, options_json, false)
}

#[napi(js_name = "renderAudio")]
pub fn render_audio_command(
    engine_id: String,
    snapshot_json: String,
    options_json: String,
) -> napi::Result<String> {
    run_render_wire(engine_id, snapshot_json, options_json, true)
}
