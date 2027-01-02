use napi_derive::napi;
use oxitone::wire::decode_project_snapshot;
use oxitone::{
    codes, resolve_beat_duration as host_resolve_beat_duration,
    resolve_tempo_span as host_resolve_tempo_span, Beat, OxitoneError, PROTOCOL_VERSION,
};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::json;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BeatDurationQuery {
    start_beat: Beat,
    duration_seconds: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TempoSpanQuery {
    start_beat: Beat,
    end_beat: Beat,
}

fn decode<T: DeserializeOwned>(query_json: &str) -> Result<T, OxitoneError> {
    serde_json::from_str(query_json).map_err(|e| {
        OxitoneError::new(codes::INVALID_PROJECT, format!("invalid timing query: {e}"))
    })
}

#[napi(js_name = "resolveBeatDuration")]
pub fn resolve_beat_duration(snapshot_json: String, query_json: String) -> napi::Result<String> {
    super::guarded(|| {
        let snapshot = decode_project_snapshot(&snapshot_json)?;
        let query: BeatDurationQuery = decode(&query_json)?;
        let duration =
            host_resolve_beat_duration(&snapshot, query.start_beat, query.duration_seconds)?;
        Ok(json!({ "protocolVersion": PROTOCOL_VERSION, "durationBeats": duration }).to_string())
    })
}

#[napi(js_name = "resolveTempoSpan")]
pub fn resolve_tempo_span(snapshot_json: String, query_json: String) -> napi::Result<String> {
    super::guarded(|| {
        let snapshot = decode_project_snapshot(&snapshot_json)?;
        let query: TempoSpanQuery = decode(&query_json)?;
        let span = host_resolve_tempo_span(&snapshot, query.start_beat, query.end_beat)?;
        Ok(json!({
            "protocolVersion": PROTOCOL_VERSION,
            "startSeconds": span.start_seconds,
            "endSeconds": span.end_seconds,
            "startBpm": span.start_bpm,
            "minBpm": span.min_bpm,
            "maxBpm": span.max_bpm,
        })
        .to_string())
    })
}
