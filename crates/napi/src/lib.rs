//! oxitone-napi — thin versioned bridge delegating to [`oxitone::Engine`].
//! Errors cross the boundary as JSON-serialized `OxitoneError` (`{code, message, path?}`).
//! Panics are caught and mapped to `RealtimeFault` so no Rust panic reaches JS.

use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use napi::{Error, Status};
use napi_derive::napi;
use oxitone::wire::{decode_project_snapshot, encode_project_snapshot, EngineOptions};
use oxitone::{codes, CompileOptions, Engine, OxitoneError, PROTOCOL_VERSION};
use serde::Serialize;

mod export;
mod import;
mod plugins;
mod samples;
mod timing;
mod transport;
mod vst3;
mod vst3_control;

#[cfg(test)]
#[path = "../tests/unit/tests.rs"]
mod tests;
#[cfg(test)]
#[path = "../tests/unit/tests_common.rs"]
mod tests_common;
#[cfg(test)]
#[path = "../tests/unit/tests_realtime.rs"]
mod tests_realtime;

pub use export::{export_midi, render_wav_command};
pub use import::{import_project, list_import_formats};
pub use plugins::{
    get_plugin_diagnostics, get_plugin_info, inspect_oxp, register_oxp, register_plugin,
};
pub use samples::{cache_sample, encode_ogg_vorbis, inspect_sample};
pub use timing::{resolve_beat_duration, resolve_tempo_span};
pub use transport::{
    enqueue_transport, get_diagnostics, get_output_latency, list_output_devices, set_parameter,
};
pub use vst3::register_vst3;
pub use vst3_control::{control_vst3_instance, get_vst3_instances};

type EngineHandle = Arc<Mutex<Engine>>;

fn registry() -> &'static Mutex<HashMap<String, EngineHandle>> {
    static REGISTRY: OnceLock<Mutex<HashMap<String, EngineHandle>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

fn lock_registry() -> MutexGuard<'static, HashMap<String, EngineHandle>> {
    registry().lock().unwrap_or_else(|e| e.into_inner())
}

static NEXT_ENGINE: AtomicU64 = AtomicU64::new(1);

#[derive(Serialize)]
struct WireError<'a> {
    code: &'a str,
    message: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<&'a str>,
}

pub(crate) fn to_napi_error(err: &OxitoneError) -> Error {
    let wire = WireError {
        code: err.code,
        message: &err.message,
        path: err.path.as_deref(),
    };
    let message = serde_json::to_string(&wire).unwrap_or_else(|_| {
        format!(
            "{{\"code\":\"{}\",\"message\":\"serialization failed\"}}",
            err.code
        )
    });
    Error::new(Status::GenericFailure, message)
}

fn internal_fault(message: &str) -> Error {
    to_napi_error(&OxitoneError::new(codes::REALTIME_FAULT, message))
}

pub(crate) fn guarded<T, F>(f: F) -> napi::Result<T>
where
    F: FnOnce() -> Result<T, OxitoneError>,
{
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(result) => result.map_err(|e| to_napi_error(&e)),
        Err(_) => Err(internal_fault("internal native panic")),
    }
}

pub(crate) fn unknown_engine(engine_id: &str) -> OxitoneError {
    OxitoneError::new(
        codes::INVALID_PROJECT,
        format!("unknown engine id: {engine_id}"),
    )
}

pub(crate) fn get_engine(engine_id: &str) -> Result<EngineHandle, OxitoneError> {
    lock_registry()
        .get(engine_id)
        .cloned()
        .ok_or_else(|| unknown_engine(engine_id))
}

pub(crate) fn with_engine<T>(
    engine_id: &str,
    f: impl FnOnce(&mut Engine) -> Result<T, OxitoneError>,
) -> Result<T, OxitoneError> {
    let handle = get_engine(engine_id)?;
    let mut engine = handle.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut engine)
}

#[napi(js_name = "createEngine")]
pub fn create_engine(options_json: Option<String>) -> napi::Result<String> {
    guarded(|| {
        let options = match options_json {
            Some(json) => Some(serde_json::from_str::<EngineOptions>(&json).map_err(|e| {
                OxitoneError::new(
                    codes::INVALID_PROJECT,
                    format!("invalid engine options: {e}"),
                )
            })?),
            None => None,
        };
        let engine = Engine::new(options)?;
        let audio_backend = engine.audio_backend();
        let id = format!("eng_{:016x}", NEXT_ENGINE.fetch_add(1, Ordering::Relaxed));
        lock_registry().insert(id.clone(), Arc::new(Mutex::new(engine)));
        Ok(serde_json::json!({
            "engineId": id,
            "protocolVersion": PROTOCOL_VERSION,
            "audioBackend": audio_backend,
        })
        .to_string())
    })
}

#[cfg(test)]
pub(crate) fn compile(engine_id: String, snapshot_json: String) -> napi::Result<String> {
    compile_with_options(engine_id, snapshot_json, None)
}

#[napi(js_name = "compile")]
pub fn compile_with_options(
    engine_id: String,
    snapshot_json: String,
    compile_options_json: Option<String>,
) -> napi::Result<String> {
    guarded(|| {
        let snapshot = decode_project_snapshot(&snapshot_json)?;
        #[derive(serde::Deserialize, Default)]
        #[serde(rename_all = "camelCase")]
        struct WireCompileOptions {
            asset_base_dir: Option<String>,
        }
        let wire_opts = match compile_options_json {
            Some(json) => serde_json::from_str::<WireCompileOptions>(&json).map_err(|e| {
                OxitoneError::new(
                    codes::INVALID_PROJECT,
                    format!("invalid compile options: {e}"),
                )
            })?,
            None => WireCompileOptions::default(),
        };
        let compile_options = CompileOptions {
            asset_base_dir: wire_opts.asset_base_dir.map(PathBuf::from),
        };
        with_engine(&engine_id, |engine| {
            engine.compile_with_options(&snapshot, &compile_options)
        })?;
        encode_project_snapshot(&snapshot)
    })
}

#[napi(js_name = "dispose")]
pub fn dispose(engine_id: String) -> napi::Result<()> {
    match catch_unwind(AssertUnwindSafe(|| lock_registry().remove(&engine_id))) {
        Ok(_) => Ok(()),
        Err(_) => Err(internal_fault("internal native panic")),
    }
}

#[napi(js_name = "getProtocolVersion")]
pub fn get_protocol_version() -> String {
    PROTOCOL_VERSION.to_string()
}

#[napi(js_name = "getEngineVersion")]
pub fn get_engine_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
