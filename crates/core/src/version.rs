//! Protocol and project format version gates. Mirrors `packages/protocol/src/base/version.ts`.

use crate::error::{codes, OxitoneError};

/// Current protocol version (`major.minor`).
pub const PROTOCOL_VERSION: &str = "1.7";
pub const PROTOCOL_MAJOR: u64 = 1;
pub const PROTOCOL_MINOR: u64 = 7;

/// Current portable `oxitone.project.json` format version (`major.minor`).
pub const PROJECT_FORMAT_VERSION: &str = "1.0";
pub const PROJECT_FORMAT_MAJOR: u64 = 1;
pub const PROJECT_FORMAT_MINOR: u64 = 0;

fn check_major_minor(
    version: &str,
    label: &str,
    expected_major: u64,
    expected_minor: u64,
    expected_display: &str,
) -> Result<(), OxitoneError> {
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
                format!("malformed {label}: {version:?} (expected {expected_display})"),
            )
        })?;
    if major == expected_major && minor <= expected_minor {
        return Ok(());
    }
    let hint = if major > expected_major || (major == expected_major && minor > expected_minor) {
        "upgrade oxitone (`oxitone upgrade`) to open newer projects"
    } else {
        "migrate the project to the current major format"
    };
    Err(OxitoneError::new(
        codes::PROTOCOL_VERSION_UNSUPPORTED,
        format!("unsupported {label} {version}; this build supports {expected_display} ({hint})"),
    ))
}

/// Validate a `protocolVersion` string from a wire message. Unknown major
/// versions and minors newer than this build are rejected.
pub fn check_protocol_version(version: &str) -> Result<(), OxitoneError> {
    check_major_minor(
        version,
        "protocolVersion",
        PROTOCOL_MAJOR,
        PROTOCOL_MINOR,
        PROTOCOL_VERSION,
    )
}

/// Validate a portable `oxitone.project.json` `formatVersion` string (`major.minor`).
pub fn check_project_format_version(version: &str) -> Result<(), OxitoneError> {
    check_major_minor(
        version,
        "project formatVersion",
        PROJECT_FORMAT_MAJOR,
        PROJECT_FORMAT_MINOR,
        PROJECT_FORMAT_VERSION,
    )
}

#[cfg(test)]
#[path = "../tests/unit/version.rs"]
mod tests;
