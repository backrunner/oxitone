//! Explicit VST3 registration; delegating to [`oxitone::Engine::register_vst3`].
use super::*;

#[napi(js_name = "registerVst3")]
pub fn register_vst3(engine_id: String, options_json: String) -> napi::Result<String> {
    guarded(|| {
        #[cfg(target_os = "macos")]
        {
            let options: oxitone::Vst3RegistrationOptions = serde_json::from_str(&options_json)
                .map_err(|e| OxitoneError::new("PluginConfigInvalid", e.to_string()))?;
            let registration = with_engine(&engine_id, |engine| engine.register_vst3(options))?;
            serde_json::to_string(&registration)
                .map_err(|e| OxitoneError::new(codes::REALTIME_FAULT, e.to_string()))
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (engine_id, options_json);
            Err(OxitoneError::new(
                "PluginCapabilityUnsupported",
                "VST3 project hosting currently requires macOS",
            ))
        }
    })
}
