//! Isolated VST3 host and bounded native audio transport, shared by SDK and engine adapters.
#[cfg(all(feature = "stream", feature = "host", unix))]
mod control;
#[cfg(all(feature = "stream", feature = "host", unix))]
mod edit;
#[cfg(all(feature = "host", target_os = "macos"))]
pub mod editor;
pub mod host;
#[cfg(all(feature = "stream", unix))]
pub mod stream;
pub mod wire;

#[derive(Debug, serde::Serialize)]
pub struct Error {
    pub code: &'static str,
    pub message: String,
}
impl Error {
    pub fn new(code: &'static str, message: impl ToString) -> Self {
        Self {
            code,
            message: message.to_string(),
        }
    }
}
pub type Result<T> = std::result::Result<T, Error>;
pub fn invalid(message: impl ToString) -> Error {
    Error::new("PluginConfigInvalid", message)
}
pub fn unsupported(message: impl ToString) -> Error {
    Error::new("PluginCapabilityUnsupported", message)
}
#[cfg(feature = "host")]
pub fn native(error: vst3_host::Error) -> Error {
    Error::new("RealtimeFault", error)
}
