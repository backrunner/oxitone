//! Static Oxitone DAW generator manifest, MCP `tools/list` schema, and user config installer.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::metal::{StemError, StemResult};

pub const PLUGIN_ID: &str = "oxitone.ace-music-v1";
pub const PLUGIN_VERSION: &str = "0.1.0";
pub const PLUGIN_DISPLAY_NAME: &str = "ACE Music V1 (Local MLX)";
pub const DEFAULT_DAEMON_HOST: &str = "127.0.0.1";
pub const DEFAULT_DAEMON_PORT: u16 = 23766;
pub const PROTOCOL_VERSION: &str = "2025-03-26";

pub fn default_plugin_cache_dir() -> PathBuf {
    if let Ok(v) = std::env::var("OXITONE_ACE_CACHE_DIR") {
        let t = v.trim();
        if !t.is_empty() {
            return PathBuf::from(t);
        }
    }
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("Library/Caches/Oxitone/Plugins/ace-music-v1")
}

pub fn default_models_dir() -> PathBuf {
    for key in ["OXITONE_ACE_MODELS_DIR", "ACEMUSIC_MODELS_DIR"] {
        if let Ok(v) = std::env::var(key) {
            let t = v.trim();
            if !t.is_empty() {
                return PathBuf::from(t);
            }
        }
    }
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("Library/Caches/Oxitone/Models/ace-music-v1")
}

pub fn resolve_user_generators_path(override_path: Option<&Path>) -> PathBuf {
    if let Some(p) = override_path {
        return p.to_path_buf();
    }
    if let Ok(v) = std::env::var("OXITONE_MCP_CONFIG") {
        let t = v.trim();
        if !t.is_empty() {
            return PathBuf::from(t);
        }
    }
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".config/oxitone/mcp-generators.json")
}

pub fn generator_actions_json() -> Value {
    json!([
        {
            "id": "generate_music",
            "title": "Generate Song / Loop",
            "kind": "generateAudio",
            "description": "Generate 48 kHz stereo WAV songs, loops, or multi-track arrangements synced to the DAW selection using Apple Silicon MLX.",
            "acceptsSelection": true,
            "acceptsReferenceAudio": true,
            "fields": [
                { "id": "prompt", "kind": "textarea", "label": "Style & Instrumentation Prompt", "required": true },
                { "id": "lyrics", "kind": "textarea", "label": "Lyrics (optional [Verse] / [Chorus] tags)" },
                { "id": "abcScore", "kind": "textarea", "label": "ABC Melody / Chord Score (optional)" },
                { "id": "instrumental", "kind": "toggle", "label": "Instrumental Only", "defaultToggle": false },
                { "id": "autoSplitStems", "kind": "select", "label": "Output Mode / Auto-Split Stems", "options": ["off", "12-stem", "16-stem", "4-stem", "2-stem"], "defaultText": "off" },
                { "id": "pruneSilentStems", "kind": "toggle", "label": "Skip Silent Stem Tracks (<-60 dBFS)", "defaultToggle": true },
                { "id": "precision", "kind": "select", "label": "MLX LM Precision", "options": ["4-bit", "8-bit"], "defaultText": "4-bit" },
                { "id": "loopDepth", "kind": "select", "label": "Looped Transformer Depth", "options": ["2", "1", "3"], "defaultText": "2" },
                { "id": "seed", "kind": "number", "label": "Seed (-1 for random)", "defaultNumber": -1, "min": -1, "max": 2147483647 }
            ]
        },
        {
            "id": "split_stems",
            "title": "Split Stems (Suno 12 / 16)",
            "kind": "transformAudio",
            "description": "Demix the selected Arrangement WAV clip into phase-conserving Suno 12-stem or 16-stem (+Drum Kit) tracks via pure-Rust Metal RoFormer.",
            "acceptsSelection": false,
            "acceptsReferenceAudio": false,
            "fields": [
                { "id": "mode", "kind": "select", "label": "Stem Breakdown", "options": ["12-stem", "16-stem", "4-stem", "2-stem"], "defaultText": "12-stem" },
                { "id": "pruneSilentStems", "kind": "toggle", "label": "Skip Silent Stem Tracks (<-60 dBFS)", "defaultToggle": true },
                { "id": "preserveMixResidual", "kind": "toggle", "label": "Exact Mix Conservation (FX / Other Residual)", "defaultToggle": true }
            ]
        },
        {
            "id": "retake_music",
            "title": "Retake / Variation",
            "kind": "transformAudio",
            "description": "Generate a fresh musical variation or continuation aligned to the selected clip's BPM and bar length.",
            "acceptsSelection": true,
            "acceptsReferenceAudio": true,
            "fields": [
                { "id": "prompt", "kind": "textarea", "label": "Variation Style Prompt", "required": true },
                { "id": "lyrics", "kind": "textarea", "label": "Lyrics (optional)" },
                { "id": "instrumental", "kind": "toggle", "label": "Instrumental Only", "defaultToggle": false },
                { "id": "seed", "kind": "number", "label": "Seed (-1 for random)", "defaultNumber": -1, "min": -1, "max": 2147483647 }
            ]
        }
    ])
}

pub fn mcp_tools_schema() -> Value {
    json!([
        {
            "name": "generate_music",
            "title": "Generate Song / Loop",
            "description": "Generate 48 kHz stereo WAV songs, loops, or multi-track arrangements synced to the DAW selection using Apple Silicon MLX.",
            "inputSchema": {
                "type": "object",
                "required": ["prompt"],
                "properties": {
                    "prompt": { "type": "string", "title": "Style & Instrumentation Prompt", "maxLength": 4096 },
                    "lyrics": { "type": "string", "title": "Lyrics (optional [Verse] / [Chorus] tags)", "maxLength": 8192 },
                    "abcScore": { "type": "string", "title": "ABC Melody / Chord Score (optional)", "maxLength": 8192 },
                    "instrumental": { "type": "boolean", "title": "Instrumental Only", "default": false },
                    "autoSplitStems": { "type": "string", "title": "Output Mode / Auto-Split Stems", "enum": ["off", "12-stem", "16-stem", "4-stem", "2-stem"], "default": "off" },
                    "pruneSilentStems": { "type": "boolean", "title": "Skip Silent Stem Tracks (<-60 dBFS)", "default": true },
                    "precision": { "type": "string", "title": "MLX LM Precision", "enum": ["4-bit", "8-bit"], "default": "4-bit" },
                    "loopDepth": { "type": "string", "title": "Looped Transformer Depth", "enum": ["2", "1", "3"], "default": "2" },
                    "seed": { "type": "integer", "title": "Seed (-1 for random)", "default": -1, "minimum": -1, "maximum": 2147483647 },
                    "bpm": { "type": "number" },
                    "timeSignature": { "type": "array", "items": { "type": "number" } },
                    "startBeat": { "type": "number" },
                    "durationBeats": { "type": "number" },
                    "bars": { "type": "number" },
                    "durationSeconds": { "type": "number" },
                    "referenceAudioPath": { "type": "string" }
                }
            }
        },
        {
            "name": "split_stems",
            "title": "Split Stems (Suno 12 / 16)",
            "description": "Demix the selected Arrangement WAV clip into phase-conserving Suno 12-stem or 16-stem (+Drum Kit) tracks via pure-Rust Metal RoFormer.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "mode": { "type": "string", "title": "Stem Breakdown", "enum": ["12-stem", "16-stem", "4-stem", "2-stem"], "default": "12-stem" },
                    "pruneSilentStems": { "type": "boolean", "title": "Skip Silent Stem Tracks (<-60 dBFS)", "default": true },
                    "preserveMixResidual": { "type": "boolean", "title": "Exact Mix Conservation (FX / Other Residual)", "default": true },
                    "bpm": { "type": "number" },
                    "durationBeats": { "type": "number" },
                    "durationSeconds": { "type": "number" },
                    "sourceAudioPath": { "type": "string" }
                }
            }
        },
        {
            "name": "retake_music",
            "title": "Retake / Variation",
            "description": "Generate a fresh musical variation or continuation aligned to the selected clip's BPM and bar length.",
            "inputSchema": {
                "type": "object",
                "required": ["prompt"],
                "properties": {
                    "prompt": { "type": "string", "title": "Variation Style Prompt", "maxLength": 4096 },
                    "lyrics": { "type": "string", "title": "Lyrics (optional)", "maxLength": 8192 },
                    "instrumental": { "type": "boolean", "title": "Instrumental Only", "default": false },
                    "seed": { "type": "integer", "title": "Seed (-1 for random)", "default": -1, "minimum": -1, "maximum": 2147483647 },
                    "bpm": { "type": "number" },
                    "timeSignature": { "type": "array", "items": { "type": "number" } },
                    "durationBeats": { "type": "number" },
                    "durationSeconds": { "type": "number" },
                    "sourceAudioPath": { "type": "string" },
                    "referenceAudioPath": { "type": "string" }
                }
            }
        }
    ])
}

pub fn install_user_generator(
    config_override: Option<&Path>,
    daemon_url: Option<&str>,
) -> StemResult<PathBuf> {
    let config_path = resolve_user_generators_path(config_override);
    let mut existing = read_generators_list(&config_path)?;
    existing.retain(|item| item.get("generatorId").and_then(Value::as_str) != Some(PLUGIN_ID));

    let exe = std::env::current_exe()?;
    let mut args = vec![json!("mcp-stdio")];
    if let Some(url) = daemon_url.filter(|s| !s.trim().is_empty()) {
        args.push(json!("--daemon-url"));
        args.push(json!(url));
    }

    existing.push(json!({
        "kind": "mcp",
        "generatorId": PLUGIN_ID,
        "version": PLUGIN_VERSION,
        "displayName": PLUGIN_DISPLAY_NAME,
        "vendor": "Oxitone",
        "license": "MPL-2.0",
        "transport": {
            "kind": "stdio",
            "command": exe.to_string_lossy(),
            "args": args,
        },
        "polling": {
            "statusTool": "get_task_status",
            "taskIdField": "taskId",
            "statusArgField": "taskId",
            "statusField": "status",
            "completedValues": ["complete", "completed", "succeeded", "done"],
            "failedValues": ["failed", "error", "cancelled"],
            "intervalMs": 400,
            "maxAttempts": 600
        },
        "actions": generator_actions_json()
    }));

    write_generators_atomic(&config_path, &existing)?;
    Ok(config_path)
}

pub fn uninstall_user_generator(config_override: Option<&Path>) -> StemResult<(PathBuf, bool)> {
    let config_path = resolve_user_generators_path(config_override);
    let mut existing = read_generators_list(&config_path)?;
    let before = existing.len();
    existing.retain(|item| item.get("generatorId").and_then(Value::as_str) != Some(PLUGIN_ID));
    let removed = existing.len() != before;
    if removed {
        write_generators_atomic(&config_path, &existing)?;
    }
    Ok((config_path, removed))
}

fn read_generators_list(path: &Path) -> StemResult<Vec<Value>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = std::fs::read_to_string(path)?;
    let parsed: Value =
        serde_json::from_str(&raw).map_err(|e| StemError::Weights(format!("bad manifest: {e}")))?;
    if parsed.get("formatVersion").and_then(Value::as_u64) != Some(1) {
        return Err(StemError::Weights(format!(
            "Unsupported generator manifest format at {}",
            path.display()
        )));
    }
    Ok(parsed
        .get("generators")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default())
}

fn write_generators_atomic(path: &Path, generators: &[Value]) -> StemResult<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    let body = serde_json::to_string_pretty(&json!({
        "formatVersion": 1,
        "generators": generators,
    }))
    .map_err(|e| StemError::Weights(e.to_string()))?;
    std::fs::write(&tmp, format!("{body}\n"))?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}
