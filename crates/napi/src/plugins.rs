//! Thin N-API wrappers for per-engine plugin registration, OXP inspection, and diagnostics.

use std::path::Path;

use napi_derive::napi;
use oxitone::wire::{RegisterOxpOptions, RegisterPluginOptions};
use oxitone::{codes, OxitoneError};

use super::{guarded, with_engine};

#[napi(js_name = "getPluginInfo")]
pub fn get_plugin_info(
    engine_id: String,
    plugin_id: String,
    plugin_version: String,
) -> napi::Result<String> {
    guarded(|| {
        let info = with_engine(&engine_id, |engine| {
            engine.plugin_info(&plugin_id, &plugin_version)
        })?;
        serde_json::to_string(&info)
            .map_err(|e| OxitoneError::new(codes::REALTIME_FAULT, e.to_string()))
    })
}

#[napi(js_name = "registerPlugin")]
pub fn register_plugin(engine_id: String, options_json: String) -> napi::Result<String> {
    guarded(|| {
        let options: RegisterPluginOptions = serde_json::from_str(&options_json)
            .map_err(|e| OxitoneError::new(codes::PLUGIN_MANIFEST_MISMATCH, e.to_string()))?;
        let registration = with_engine(&engine_id, |engine| engine.register_plugin(&options))?;
        serde_json::to_string(&registration)
            .map_err(|e| OxitoneError::new(codes::REALTIME_FAULT, e.to_string()))
    })
}

#[napi(js_name = "registerOxp")]
pub fn register_oxp(engine_id: String, options_json: String) -> napi::Result<String> {
    guarded(|| {
        let options: RegisterOxpOptions = serde_json::from_str(&options_json)
            .map_err(|e| OxitoneError::new(codes::PLUGIN_MANIFEST_MISMATCH, e.to_string()))?;
        let registration = with_engine(&engine_id, |engine| engine.register_oxp(&options))?;
        serde_json::to_string(&registration)
            .map_err(|e| OxitoneError::new(codes::REALTIME_FAULT, e.to_string()))
    })
}

#[napi(js_name = "inspectOxp")]
pub fn inspect_oxp(path: String) -> napi::Result<String> {
    guarded(|| {
        let inspection = oxitone::inspect_oxp(Path::new(&path))?;
        serde_json::to_string(&inspection)
            .map_err(|e| OxitoneError::new(codes::REALTIME_FAULT, e.to_string()))
    })
}

#[napi(js_name = "getPluginDiagnostics")]
pub fn get_plugin_diagnostics(engine_id: String) -> napi::Result<String> {
    guarded(|| {
        let diagnostics = with_engine(&engine_id, |engine| Ok(engine.plugin_diagnostics()))?;
        serde_json::to_string(&diagnostics)
            .map_err(|e| OxitoneError::new(codes::REALTIME_FAULT, e.to_string()))
    })
}
