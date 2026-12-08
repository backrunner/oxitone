//! Protocol version gate. Mirrors `packages/protocol/src/version.ts`.

use crate::error::{codes, OxitoneError};

/// Current protocol version (`major.minor`).
pub const PROTOCOL_VERSION: &str = "1.7";
pub const PROTOCOL_MAJOR: u64 = 1;
pub const PROTOCOL_MINOR: u64 = 7;

/// Validate a `protocolVersion` string from a wire message. Unknown major
/// versions and minors newer than this build are rejected.
pub fn check_protocol_version(version: &str) -> Result<(), OxitoneError> {
    let (major, minor) = version
        .split_once('.')
        .and_then(
            |(major, minor)| match (major.parse::<u64>(), minor.parse::<u64>()) {
                (Ok(major), Ok(minor)) => Some((major, minor)),
                _ => None,
            },
        )
        .ok_or_else(|| {
            OxitoneError::new(
                codes::PROTOCOL_VERSION_UNSUPPORTED,
                format!("malformed protocolVersion: {version:?}"),
            )
        })?;
    if major != PROTOCOL_MAJOR || minor > PROTOCOL_MINOR {
        return Err(OxitoneError::new(
            codes::PROTOCOL_VERSION_UNSUPPORTED,
            format!("unsupported protocolVersion {version}; this build speaks {PROTOCOL_VERSION}"),
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/unit/version.rs"]
mod tests;
