//! Thin N-API wrappers for transport commands, parameters, devices, latency, and diagnostics.

use napi_derive::napi;
use oxitone::wire::NativeCommand;
use oxitone::{codes, list_output_devices as host_output_devices, OxitoneError, TransportState};

use super::{guarded, with_engine};

fn transport_state_str(state: TransportState) -> &'static str {
    match state {
        TransportState::Stopped => "stopped",
        TransportState::Playing => "playing",
        TransportState::Paused => "paused",
        TransportState::Rendering => "rendering",
    }
}

#[napi(js_name = "enqueueTransport")]
pub fn enqueue_transport(engine_id: String, command_json: String) -> napi::Result<String> {
    guarded(|| {
        let command: NativeCommand = serde_json::from_str(&command_json).map_err(|e| {
            OxitoneError::new(
                codes::INVALID_PROJECT,
                format!("invalid transport command: {e}"),
            )
        })?;
        let status = with_engine(&engine_id, |engine| engine.enqueue_wire_transport(command))?;
        Ok(serde_json::json!({
            "state": transport_state_str(status.state),
            "cursor": status.cursor.to_string(),
        })
        .to_string())
    })
}

#[napi(js_name = "setParameter")]
pub fn set_parameter(
    engine_id: String,
    entity_id: String,
    parameter_id: String,
    value: f64,
    at_frame: Option<String>,
) -> napi::Result<()> {
    guarded(|| {
        let at_frame = at_frame
            .map(|raw| {
                raw.parse::<u64>().map_err(|_| {
                    OxitoneError::new(
                        codes::INVALID_PROJECT,
                        format!("atFrame must be an unsigned decimal string, got {raw:?}"),
                    )
                })
            })
            .transpose()?;
        with_engine(&engine_id, |engine| {
            engine.set_parameter(entity_id, parameter_id, value, at_frame)
        })
    })
}

/// Audio output devices visible to CoreAudio (04-api-contracts.md
/// `OutputDeviceInfo`), default device first.
#[napi(js_name = "listOutputDevices")]
pub fn list_output_devices() -> napi::Result<String> {
    guarded(|| {
        let devices = host_output_devices()?;
        let wire: Vec<serde_json::Value> = devices
            .iter()
            .map(|device| {
                serde_json::json!({
                    "id": device.id,
                    "name": device.name,
                    "nominalSampleRates": device.nominal_sample_rates,
                    "bufferFrameSizeRange": [
                        device.buffer_frame_size_range.0,
                        device.buffer_frame_size_range.1,
                    ],
                    "isDefault": device.is_default,
                })
            })
            .collect();
        serde_json::to_string(&wire).map_err(|e| {
            OxitoneError::new(
                codes::REALTIME_FAULT,
                format!("device list serialization: {e}"),
            )
        })
    })
}

/// Output latency breakdown for a playing engine (04-api-contracts.md
/// `OutputLatency`; frames at the project sample rate, decimal strings).
/// Fails with `DeviceUnavailable` until the engine has started playback.
#[napi(js_name = "getOutputLatency")]
pub fn get_output_latency(engine_id: String) -> napi::Result<String> {
    guarded(|| {
        let report = with_engine(&engine_id, |engine| engine.output_latency())?;
        Ok(serde_json::json!({
            "projectSampleRate": report.project_sample_rate,
            "deviceSampleRate": report.device_sample_rate,
            "frames": report.frames.to_string(),
            "seconds": report.seconds,
            "breakdown": {
                "ring": report.ring.to_string(),
                "resampler": report.resampler.to_string(),
                "deviceBuffer": report.device_buffer.to_string(),
                "safetyOffset": report.safety_offset.to_string(),
                "deviceLatency": report.device_latency.to_string(),
            },
        })
        .to_string())
    })
}

/// Realtime diagnostics snapshot: atomic counters, `engineLoad` EMA, ring
/// occupancy, block-time percentiles and the diagnostic events raised
/// since the last call (05-performance-and-benchmarks.md §诊断).
#[napi(js_name = "getDiagnostics")]
pub fn get_diagnostics(engine_id: String) -> napi::Result<String> {
    guarded(|| {
        let diag = with_engine(&engine_id, |engine| engine.diagnostics())?;
        let events: Vec<serde_json::Value> = diag
            .snapshot
            .events
            .iter()
            .map(|event| {
                serde_json::json!({
                    "code": event.code,
                    "severity": event.severity.as_str(),
                    "frame": event.frame.to_string(),
                    "message": event.message(),
                })
            })
            .collect();
        Ok(serde_json::json!({
            "state": transport_state_str(diag.state),
            "cursor": diag.cursor.to_string(),
            "blocks": diag.snapshot.blocks,
            "deadlineMisses": diag.snapshot.deadline_misses,
            "xruns": diag.snapshot.xruns,
            "nanBlocks": diag.snapshot.nan_blocks,
            "queueDrops": diag.snapshot.queue_drops,
            "performanceWarnings": diag.snapshot.performance_warnings,
            "engineLoad": diag.snapshot.engine_load,
            "ringOccupancyFrames": diag.snapshot.ring_occupancy_frames,
            "blockTimeNs": {
                "p50": diag.snapshot.block_time_p50_ns,
                "p95": diag.snapshot.block_time_p95_ns,
                "p99": diag.snapshot.block_time_p99_ns,
                "max": diag.snapshot.block_time_max_ns,
            },
            "events": events,
        })
        .to_string())
    })
}
