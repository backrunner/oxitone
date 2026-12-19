//! Execution handlers for `split_stems`, `generate_music`, and `retake_music` GPU tasks.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use acemusic_mlx::{
    ensure_flash_weights, write_wav_24bit_atomic, AceError, AceMusicEngine, EngineConfig,
    GenerationRequest, DEFAULT_TARGET_LUFS,
};
use serde_json::{json, Value};

use crate::metal::StemError;
use crate::stems::audio_file::{
    deinterleave_stereo, read_audio_stereo, sanitize_stem_filename, write_stem_wav_f32_atomic,
};
use crate::stems::{HierarchicalRoFormerSeparator, StemMode};
use crate::weights::ensure_roformer_stem_weights;

pub(super) enum TaskExecError {
    Cancelled,
    Message(String),
}

impl From<StemError> for TaskExecError {
    fn from(e: StemError) -> Self {
        match e {
            StemError::Cancelled => Self::Cancelled,
            other => Self::Message(other.to_string()),
        }
    }
}

impl From<AceError> for TaskExecError {
    fn from(e: AceError) -> Self {
        match e {
            AceError::Cancelled => Self::Cancelled,
            other => Self::Message(other.to_string()),
        }
    }
}

impl From<std::io::Error> for TaskExecError {
    fn from(e: std::io::Error) -> Self {
        Self::Message(e.to_string())
    }
}

pub(super) fn run_split_stems_action(
    models_dir: &Path,
    out_dir: &Path,
    args: &Value,
    stem_sep: &Mutex<HierarchicalRoFormerSeparator>,
    set_prog: &dyn Fn(&str),
    is_cancelled: &dyn Fn() -> bool,
) -> Result<Value, TaskExecError> {
    let src = args
        .get("sourceAudioPath")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let src_path = PathBuf::from(src);
    if src.is_empty() || !src_path.is_file() {
        return Err(TaskExecError::Message(
            "Select an Arrangement audio clip first (sourceAudioPath is missing)".into(),
        ));
    }
    let mode_str = args
        .get("mode")
        .and_then(Value::as_str)
        .unwrap_or("12-stem");
    let mode = StemMode::parse(mode_str).unwrap_or(StemMode::TwelveStem);
    let prune = args
        .get("pruneSilentStems")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let preserve = args
        .get("preserveMixResidual")
        .and_then(Value::as_bool)
        .unwrap_or(true);

    set_prog("Checking RoFormer stem weights...");
    ensure_roformer_stem_weights(models_dir, true)?;
    let (mix_pcm, frames, sr) = read_audio_stereo(&src_path)?;
    let mut report = |m: &str| set_prog(m);
    let stems = stem_sep.lock().unwrap().separate(
        &mix_pcm,
        frames,
        sr,
        mode,
        prune,
        preserve,
        Some(&mut report),
        Some(is_cancelled),
    )?;

    let mut entries = Vec::with_capacity(stems.len());
    for (idx, stem) in stems.iter().enumerate() {
        let wav_path = out_dir.join(sanitize_stem_filename(idx + 1, &stem.name));
        write_stem_wav_f32_atomic(&wav_path, &stem.pcm_stereo_ch_first, frames, sr)?;
        entries.push(json!({ "name": stem.name, "path": wav_path.to_string_lossy() }));
    }
    let mut out = json!({
        "kind": "audioStems",
        "label": format!("ACE {} ({} tracks)", mode.as_str(), entries.len()),
        "stems": entries,
    });
    if let Some(db) = args
        .get("durationBeats")
        .and_then(Value::as_f64)
        .filter(|&b| b > 0.0)
    {
        out.as_object_mut()
            .unwrap()
            .insert("durationBeats".into(), json!(db));
    }
    Ok(out)
}

pub(super) fn run_generate_action(
    models_dir: &Path,
    out_dir: &Path,
    args: &Value,
    ace_engine: &Mutex<Option<AceMusicEngine>>,
    stem_sep: &Mutex<HierarchicalRoFormerSeparator>,
    set_prog: &dyn Fn(&str),
    is_cancelled: &dyn Fn() -> bool,
) -> Result<Value, TaskExecError> {
    let prompt = args
        .get("prompt")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if prompt.is_empty() {
        return Err(TaskExecError::Message("Prompt is required".into()));
    }
    let precision = args
        .get("precision")
        .and_then(Value::as_str)
        .unwrap_or("4-bit");
    let bits: u8 = if precision == "8-bit" { 8 } else { 4 };
    let loop_depth: u8 = args
        .get("loopDepth")
        .and_then(|v| {
            v.as_u64()
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        })
        .unwrap_or(2) as u8;

    set_prog("Checking ACE-Music-V1 MLX weights...");
    ensure_flash_weights(Some(models_dir), bits)?;

    let (gen_out, keep_resident) = {
        let mut guard = ace_engine.lock().unwrap();
        let reload = match guard.as_ref() {
            None => true,
            Some(e) => e.config().weight_bits != bits || e.config().loop_depth != loop_depth,
        };
        if reload {
            set_prog("Loading native ACE-Music-V1 MLX weights...");
            *guard = None;
            *guard = Some(AceMusicEngine::new(
                Some(models_dir),
                EngineConfig {
                    weight_bits: bits,
                    loop_depth,
                    use_custom_metal: true,
                    keep_models_resident: None,
                },
            )?);
        }
        let eng = guard.as_ref().unwrap();
        let keep = eng.hardware().keep_all_models_resident;
        let req = build_gen_request(&prompt, args);
        let mut report = |m: &str| set_prog(m);
        let out = eng.generate_with_callbacks(&req, Some(&mut report), None, Some(is_cancelled))?;
        (out, keep)
    };

    let mix_wav = out_dir.join("00-generated-mix.wav");
    write_wav_24bit_atomic(&mix_wav, &gen_out.pcm_interleaved_f32, gen_out.sample_rate)?;

    let bpm = args.get("bpm").and_then(Value::as_f64);
    let dur_beats = args.get("durationBeats").and_then(Value::as_f64);
    let actual_beats = bpm
        .map(|b| ((gen_out.duration_seconds as f64) * b / 60.0 * 10000.0).round() / 10000.0)
        .or(dur_beats);

    let auto_split = args
        .get("autoSplitStems")
        .and_then(Value::as_str)
        .unwrap_or("off");
    if let Some(stem_mode) = StemMode::parse(auto_split) {
        if !keep_resident {
            if let Ok(mut guard) = ace_engine.lock() {
                if let Some(eng) = guard.as_ref() {
                    eng.unload_all();
                }
                *guard = None;
            }
        }
        set_prog(&format!(
            "Auto-splitting generated song into {} tracks...",
            stem_mode.as_str()
        ));
        ensure_roformer_stem_weights(models_dir, true)?;
        let (stereo_ch_first, frames) = deinterleave_stereo(&gen_out.pcm_interleaved_f32);
        let prune = args
            .get("pruneSilentStems")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let mut report = |m: &str| set_prog(m);
        let stems = stem_sep.lock().unwrap().separate(
            &stereo_ch_first,
            frames,
            gen_out.sample_rate,
            stem_mode,
            prune,
            true,
            Some(&mut report),
            Some(is_cancelled),
        )?;

        let mut entries = Vec::with_capacity(stems.len());
        for (idx, stem) in stems.iter().enumerate() {
            let wav_path = out_dir.join(sanitize_stem_filename(idx + 1, &stem.name));
            write_stem_wav_f32_atomic(
                &wav_path,
                &stem.pcm_stereo_ch_first,
                frames,
                gen_out.sample_rate,
            )?;
            entries.push(json!({ "name": stem.name, "path": wav_path.to_string_lossy() }));
        }
        let mut res = json!({
            "kind": "audioStems",
            "label": format!("ACE Music ({})", stem_mode.as_str()),
            "stems": entries,
            "metrics": gen_out.metrics,
        });
        if let Some(ab) = actual_beats.filter(|&b| b > 0.0) {
            res.as_object_mut()
                .unwrap()
                .insert("durationBeats".into(), json!(ab));
        }
        return Ok(res);
    }

    let short_prompt: String = prompt.chars().take(36).collect();
    let mut take = json!({
        "label": format!("ACE V1 · {} (seed {})", short_prompt, gen_out.seed),
        "path": mix_wav.to_string_lossy(),
    });
    if let Some(ab) = actual_beats.filter(|&b| b > 0.0) {
        take.as_object_mut()
            .unwrap()
            .insert("durationBeats".into(), json!(ab));
    }
    Ok(json!({
        "kind": "audioTakes",
        "takes": [take],
        "metrics": gen_out.metrics,
    }))
}

fn build_gen_request(prompt: &str, args: &Value) -> GenerationRequest {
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
