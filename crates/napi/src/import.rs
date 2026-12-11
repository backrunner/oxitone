//! Thin N-API bridge delegating multi-format DAW project imports to `oxitone-importers`.

use napi_derive::napi;
use oxitone::{codes, OxitoneError};
use oxitone_importers::{import_project as run_import, supported_formats, ImportOptions};

use super::guarded;

#[napi(js_name = "listImportFormats")]
pub fn list_import_formats() -> napi::Result<String> {
    guarded(|| {
        let formats = supported_formats();
        serde_json::to_string(&serde_json::json!({ "formats": formats })).map_err(|err| {
            OxitoneError::new(
                codes::REALTIME_FAULT,
                format!("failed to serialize import formats: {err}"),
            )
        })
    })
}

#[napi(js_name = "importProject")]
pub fn import_project(options_json: String) -> napi::Result<String> {
    guarded(|| {
        let options: ImportOptions = serde_json::from_str(&options_json).map_err(|err| {
            OxitoneError::new(
                codes::INVALID_PROJECT,
                format!("invalid import options JSON: {err}"),
            )
        })?;
        let result = run_import(&options)?;
        serde_json::to_string(&result).map_err(|err| {
            OxitoneError::new(
                codes::REALTIME_FAULT,
                format!("failed to serialize import result: {err}"),
            )
        })
    })
}
