//! Map the service parameters to an ACE generation request.
use acemusic_mlx::{GenerationRequest, DEFAULT_TARGET_LUFS};
use serde_json::Value;

pub(super) fn build_gen_request(prompt: &str, args: &Value) -> GenerationRequest {
    let time_sig = args
        .get("timeSignature")
        .and_then(Value::as_array)
        .and_then(|arr| {
            if arr.len() >= 2 {
                Some((arr[0].as_u64()? as u32, arr[1].as_u64()? as u32))
            } else {
                None
            }
        });
    GenerationRequest {
        prompt: prompt.to_string(),
        lyrics: args
            .get("lyrics")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        abc_score: args
            .get("abcScore")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        instrumental: args
            .get("instrumental")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        duration_seconds: args
            .get("durationSeconds")
            .and_then(Value::as_f64)
            .unwrap_or(24.0) as f32,
        bpm: args.get("bpm").and_then(Value::as_f64).map(|v| v as f32),
        time_signature: time_sig,
        keyscale: args
            .get("keyscale")
            .and_then(Value::as_str)
            .map(str::to_string),
        seed: args
            .get("seed")
            .and_then(Value::as_i64)
            .filter(|&s| s >= 0)
            .map(|s| s as u64),
        steps: args.get("steps").and_then(Value::as_u64).unwrap_or(16) as u32,
        cfg_scale: 1.0,
        use_abc_planning: false,
        streaming_first_chunk: false,
        fast_plan: args
            .get("fastPlan")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        master_target_lufs: Some(DEFAULT_TARGET_LUFS),
        ..GenerationRequest::default()
    }
}
