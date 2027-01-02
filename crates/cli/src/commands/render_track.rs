//! `--track` takes a name or an ID. The engine only knows IDs, so resolve it once the project is loaded.
use oxitone::wire::TrackSpec;
use oxitone_core::{codes, OxitoneError};

fn label(track: &TrackSpec) -> String {
    match &track.name {
        Some(name) => format!("{name} ({})", track.id),
        None => track.id.clone(),
    }
}

/// An ID wins over a name. A name must belong to exactly one track.
pub(super) fn find(tracks: &[TrackSpec], wanted: &str) -> Result<String, OxitoneError> {
    if tracks.iter().any(|track| track.id == wanted) {
        return Ok(wanted.to_owned());
    }
    let named: Vec<&str> = tracks
        .iter()
        .filter(|track| track.name.as_deref() == Some(wanted))
        .map(|track| track.id.as_str())
        .collect();
    if let [id] = named[..] {
        return Ok(id.to_owned());
    }
    let message = if named.is_empty() {
        let known: Vec<String> = tracks.iter().map(label).collect();
        let known = if known.is_empty() {
            "none".to_owned()
        } else {
            known.join(", ")
        };
        format!("No track {wanted:?}. Tracks: {known}")
    } else {
        format!(
            "Several tracks are named {wanted:?}. Use an ID: {}",
            named.join(", ")
        )
    };
    Err(OxitoneError::with_path(
        codes::INVALID_PROJECT,
        message,
        "track",
    ))
}

/// Keep a default output readable and inside its folder whatever the track is called.
pub(super) fn file_suffix(wanted: &str) -> String {
    let safe: String = wanted
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '_' | ' ' | '.' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("-{safe}")
}
