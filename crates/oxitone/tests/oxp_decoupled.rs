//! End-to-end tests proving full host/plugin decoupling via standalone `.oxp` packages:
//! - Solid `OXP1` binary (deflate & 4KB-aligned store) and unpacked directory bundle (`*.oxp/`)
//! - `EngineOptions { load_builtins: Some(false) }` with zero built-in plugins loaded
//! - Bitwise-identical WAV output between solid `.oxp` and bundle `.oxp/`
//! - Tamper/hash verification and `PluginFormat::Oxp` / `abi_major: Some(1)` reporting

#![forbid(unsafe_code)]

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use oxitone::oxp::{
    current_target_id, inspect_oxp, Compression, OxpBuilder, OxpPackFormat, SolidWriteOptions,
};
use oxitone::wire::{
    AllowPlugins, EffectRef, OxpPackageFormat, OxpPluginSpec, PluginManifest, RegisterOxpOptions,
};
use oxitone::{codes, AudioBackend, Engine, EngineOptions, PluginFormat, RenderOptions};

const SYNTH_C: &str = r#"
#include "oxitone_plugin.h"
#include <math.h>
#include <stdlib.h>

typedef struct {
    double sr;
    double phase;
    double freq;
    double amp;
    double gain;
} SineInst;

static void *create(const OxiHostContextV1 *host) {
    (void)host;
    SineInst *s = calloc(1, sizeof(SineInst));
    if (s) s->gain = 0.5;
    return s;
}
static void dispose(void *inst) { free(inst); }
static uint32_t prepare(void *inst, double sr, uint32_t max_block) {
    (void)max_block;
    SineInst *s = (SineInst *)inst;
    s->sr = sr > 0.0 ? sr : 48000.0;
    return 0;
}
static void reset(void *inst, uint32_t reason) {
    (void)reason;
    SineInst *s = (SineInst *)inst;
    s->phase = 0.0;
    s->amp = 0.0;
}
static uint64_t zero(const void *inst) { (void)inst; return 0; }
static uint32_t process(void *inst, const OxiProcessContextV1 *ctx) {
    SineInst *s = (SineInst *)inst;
    uint32_t ni = 0, pi = 0;
    for (uint32_t f = 0; f < ctx->frames; f++) {
        while (pi < ctx->parameter_count && ctx->parameters[pi].frame_offset == f) {
            if (ctx->parameters[pi].parameter_index == 0) s->gain = ctx->parameters[pi].value;
            pi++;
        }
        while (ni < ctx->note_count && ctx->notes[ni].frame_offset == f) {
            if (ctx->notes[ni].kind == OXI_NOTE_ON) {
                s->freq = 440.0 * pow(2.0, ((double)ctx->notes[ni].pitch - 69.0) / 12.0);
                s->amp = (double)ctx->notes[ni].velocity;
            } else {
                s->amp = 0.0;
            }
            ni++;
        }
        float v = (float)(sin(s->phase) * s->amp * s->gain * 0.4);
        s->phase += 6.28318530717958647692 * s->freq / s->sr;
        if (s->phase > 6.28318530717958647692) s->phase -= 6.28318530717958647692;
        for (uint32_t ch = 0; ch < ctx->output_count; ch++) ctx->outputs[ch][f] = v;
    }
    return 0;
}
static const OxiParamSpecV1 params[] = {
    {"gain", "Gain", OXI_NORMALIZED, 0.0, 2.0, 0.5, OXI_SMOOTH_NONE, OXI_AUDIO_RATE, 1, OXI_MAP_LINEAR}
};
static const OxiPluginDescriptorV1 desc = {
    1, 0, sizeof(OxiPluginDescriptorV1), "oxp.test.sine", "1.0.0", OXI_INSTRUMENT,
    OXI_NONE, OXI_STEREO, 0, params, 1, NULL, 0, NULL, 4
};
static const OxiPluginEntryV1 entry = {
    1, 0, sizeof(OxiPluginEntryV1), &desc, "0.1.0",
    create, dispose, prepare, process, reset, zero, zero, NULL, NULL, NULL
};
const OxiPluginEntryV1 *oxitone_plugin_entry_v1(void) { return &entry; }
"#;

fn compile_c_cdylib(source: &Path, output: &Path) {
    let include = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../include");
    let status = Command::new("cc")
        .args(["-std=c11", "-shared", "-fPIC", "-O2", "-I"])
        .arg(&include)
        .arg(source)
        .arg("-o")
        .arg(output)
        .arg("-lm")
        .status()
        .expect("cc must be available for ABI 1.0 fixture compilation");
    assert!(status.success(), "cc failed for {}", source.display());
}

fn decoupled_engine() -> Engine {
    Engine::new(Some(EngineOptions {
        audio_backend: Some(AudioBackend::Simulated),
        allow_plugins: Some(AllowPlugins::Any),
        load_builtins: Some(false),
        ..Default::default()
    }))
    .unwrap()
}

#[test]
fn decoupled_engine_runs_pure_oxp_solid_and_bundle_with_bitwise_parity() {
    let dir = common::temp_dir("oxp-decoupled");
    let target = current_target_id();
    let ext = if cfg!(target_os = "macos") {
        "dylib"
    } else if cfg!(target_os = "windows") {
        "dll"
    } else {
        "so"
    };

    // 1. Compile ABI 1.0 instrument + ABI 1.0 gain effect fixtures.
    let synth_c = dir.join("sine.c");
    std::fs::write(&synth_c, SYNTH_C).unwrap();
    let synth_lib = dir.join(format!("libsine.{ext}"));
    compile_c_cdylib(&synth_c, &synth_lib);

    let gain_c = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../render/tests/fixtures/gain.c");
    let gain_json =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../render/tests/fixtures/gain.json");
    let gain_lib = dir.join(format!("libgain.{ext}"));
    compile_c_cdylib(&gain_c, &gain_lib);

    let synth_manifest: PluginManifest = serde_json::from_value(serde_json::json!({
        "pluginId": "oxp.test.sine",
        "pluginVersion": "1.0.0",
        "abiMajor": 1,
        "abiMinor": 0,
        "minHostVersion": "0.1.0",
        "kind": "instrument",
        "inputLayout": "none",
        "outputLayout": "stereo",
        "sidechainInput": false,
        "reportsTail": false,
        "maxPolyphony": 4,
        "parameters": [{
            "id": "gain",
            "label": "Gain",
            "unit": "normalized",
            "min": 0.0,
            "max": 2.0,
            "default": 0.5,
            "smoothing": "none",
            "rate": "audio",
            "automation": true,
            "mapping": "linear"
        }]
    }))
    .unwrap();
    let gain_manifest: PluginManifest =
        serde_json::from_str(&std::fs::read_to_string(&gain_json).unwrap()).unwrap();

    let synth_spec = OxpPluginSpec {
        manifest: synth_manifest,
        display_name: "Test Sine".into(),
        vendor: "Oxitone Tests".into(),
        license: Some("MPL-2.0".into()),
        description: None,
        category: Some("synth".into()),
    };
    let gain_spec = OxpPluginSpec {
        manifest: gain_manifest,
        display_name: "Test Gain".into(),
        vendor: "Oxitone Tests".into(),
        license: Some("MPL-2.0".into()),
        description: None,
        category: Some("utility".into()),
    };

    // 2. Pack each plugin into BOTH solid OXP1 (deflate + 4KB store) AND directory bundle.
    let synth_solid_path = dir.join("oxp.test.sine.oxp");
    let synth_solid = OxpBuilder::new(synth_spec.clone())
        .add_target_file(target, &synth_lib, None, None)
        .unwrap()
        .write(
            &synth_solid_path,
            OxpPackFormat::Solid(SolidWriteOptions {
                compression: Compression::DeflateRaw,
                align_4k: false,
            }),
        )
        .unwrap();

    let synth_bundle_path = dir.join("oxp.test.sine.bundle.oxp");
    let synth_bundle = OxpBuilder::new(synth_spec)
        .add_target_file(target, &synth_lib, None, None)
        .unwrap()
        .write(&synth_bundle_path, OxpPackFormat::Bundle)
        .unwrap();

    let gain_solid_path = dir.join("fixture.gain.oxp");
    let gain_solid = OxpBuilder::new(gain_spec.clone())
        .add_target_file(target, &gain_lib, None, None)
        .unwrap()
        .write(
            &gain_solid_path,
            OxpPackFormat::Solid(SolidWriteOptions {
                compression: Compression::Store,
                align_4k: true,
            }),
        )
        .unwrap();

    let gain_bundle_path = dir.join("fixture.gain.bundle.oxp");
    let gain_bundle = OxpBuilder::new(gain_spec)
        .add_target_file(target, &gain_lib, None, None)
        .unwrap()
        .write(&gain_bundle_path, OxpPackFormat::Bundle)
        .unwrap();

    assert_eq!(
        inspect_oxp(&synth_solid_path).unwrap().format,
        OxpPackageFormat::Solid
    );
    assert_eq!(
        inspect_oxp(&synth_bundle_path).unwrap().format,
        OxpPackageFormat::Bundle
    );

    // 3. Build project using ONLY the two standalone OXP plugins.
    let mut snap = common::playable_snapshot("oxp.test.sine", "1.0.0");
    snap.channels[0]
        .instrument
        .parameters
        .insert("gain".into(), 0.8);
    snap.channels[0].effect_chain.push(EffectRef {
        instance_id: None,
        plugin_id: "fixture.gain".into(),
        plugin_version: "1.0.0".into(),
        parameters: BTreeMap::from([("gain".into(), 0.75)]),
        resources: None,
        state: None,
        bypass: None,
        mix: None,
    });

    // 4. Decoupled engine #1: solid .oxp files only, zero built-ins.
    let mut solid_engine = decoupled_engine();
    assert!(
        solid_engine
            .plugin_info("oxitone.wavetable", "1.0.0")
            .is_err(),
        "decoupled engine must not pre-register built-ins"
    );
    // Reject hash mismatch before loading.
    let bad_hash = solid_engine
        .register_oxp(&RegisterOxpOptions {
            path: synth_solid_path.to_string_lossy().into_owned(),
            expected_oxp_hash: Some("0".repeat(64)),
            expected_binary_hash: None,
            target: None,
        })
        .unwrap_err();
    assert_eq!(bad_hash.code, codes::PLUGIN_MANIFEST_MISMATCH);

    let reg_synth = solid_engine
        .register_oxp(&RegisterOxpOptions {
            path: synth_solid_path.to_string_lossy().into_owned(),
            expected_oxp_hash: Some(synth_solid.oxp_sha256.clone()),
            expected_binary_hash: None,
            target: None,
        })
        .unwrap();
    assert_eq!(reg_synth.oxp_sha256, synth_solid.oxp_sha256);
    assert_eq!(reg_synth.format, OxpPackageFormat::Solid);

    solid_engine
        .register_oxp(&RegisterOxpOptions {
            path: gain_solid_path.to_string_lossy().into_owned(),
            expected_oxp_hash: Some(gain_solid.oxp_sha256.clone()),
            expected_binary_hash: None,
            target: None,
        })
        .unwrap();

    let info = solid_engine.plugin_info("oxp.test.sine", "1.0.0").unwrap();
    assert_eq!(info.format, PluginFormat::Oxp);
    assert_eq!(info.abi_major, Some(1));

    let solid_wav = dir.join("solid.wav");
    let report = solid_engine
        .render_wav(&snap, &RenderOptions::new(&solid_wav), None)
        .unwrap();
    assert!(report.files[0].peak_dbfs > -40.0);

    // 5. Decoupled engine #2: unpacked bundle .oxp/ directories only.
    let mut bundle_engine = decoupled_engine();
    let reg_bundle = bundle_engine
        .register_oxp(&RegisterOxpOptions {
            path: synth_bundle_path.to_string_lossy().into_owned(),
            expected_oxp_hash: Some(synth_bundle.oxp_sha256.clone()),
            expected_binary_hash: None,
            target: None,
        })
        .unwrap();
    assert_eq!(reg_bundle.format, OxpPackageFormat::Bundle);
    bundle_engine
        .register_oxp(&RegisterOxpOptions {
            path: gain_bundle_path.to_string_lossy().into_owned(),
            expected_oxp_hash: Some(gain_bundle.oxp_sha256.clone()),
            expected_binary_hash: None,
            target: None,
        })
        .unwrap();

    let bundle_wav = dir.join("bundle.wav");
    bundle_engine
        .render_wav(&snap, &RenderOptions::new(&bundle_wav), None)
        .unwrap();

    assert_eq!(
        std::fs::read(&solid_wav).unwrap(),
        std::fs::read(&bundle_wav).unwrap(),
        "solid OXP1 archive and unpacked directory bundle must produce identical WAV output"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
