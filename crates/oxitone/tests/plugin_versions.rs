//! Two builds of one plugin in the same project: a finished track keeps the version it was made
//! with while another one moves on.

#![forbid(unsafe_code)]

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use oxitone::oxp::{current_target_id, OxpBuilder, OxpPackFormat, SolidWriteOptions};
use oxitone::wire::{EffectRef, OxpPluginSpec, PluginManifest, RegisterOxpOptions};
use oxitone::{codes, Engine, ProjectSnapshot, RenderOptions, StemMode};

fn repo(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

/// Build the gain fixture as a release that multiplies its output by `scale`.
fn package(dir: &Path, id: &str, version: &str, scale: &str) -> RegisterOxpOptions {
    let library = dir.join(format!("{id}-{version}.lib"));
    let source = std::fs::read_to_string(repo("crates/render/tests/fixtures/gain.c")).unwrap();
    let input = dir.join(format!("{id}-{version}.c"));
    std::fs::write(&input, source.replace("fixture.gain", id)).unwrap();
    let status = Command::new("cc")
        .args(["-std=c11", "-shared", "-fPIC", "-O2", "-I"])
        .arg(repo("include"))
        .arg(format!("-DFIXTURE_VERSION=\"{version}\""))
        .arg(format!("-DFIXTURE_SCALE={scale}"))
        .arg(&input)
        .arg("-o")
        .arg(&library)
        .status()
        .expect("cc must be available for ABI 1.0 fixture compilation");
    assert!(status.success());
    let mut manifest: PluginManifest = serde_json::from_str(
        &std::fs::read_to_string(repo("crates/render/tests/fixtures/gain.json")).unwrap(),
    )
    .unwrap();
    manifest.plugin_id = id.into();
    manifest.plugin_version = version.into();
    let path = dir.join(format!("{id}@{version}.oxp"));
    let spec = OxpPluginSpec {
        manifest,
        display_name: "Gain".into(),
        vendor: "Oxitone Tests".into(),
        license: None,
        description: None,
        category: None,
    };
    let packed = OxpBuilder::new(spec)
        .add_target_file(current_target_id(), &library, None, None)
        .unwrap()
        .write(&path, OxpPackFormat::Solid(SolidWriteOptions::default()))
        .unwrap();
    RegisterOxpOptions {
        path: path.to_string_lossy().into_owned(),
        expected_oxp_hash: Some(packed.oxp_sha256),
        expected_binary_hash: None,
        target: None,
    }
}

/// Two tracks with one channel each. Each channel runs the requested release of the effect.
fn project(versions: [&str; 2]) -> ProjectSnapshot {
    let mut snapshot = common::playable_snapshot("oxitone.wavetable", "1.0.0");
    let mut track = snapshot.tracks[0].clone();
    track.id = "trk_b".into();
    track.channel_ids = vec!["chn_b".into()];
    track.pattern_clip_ids = vec!["pcl_b".into()];
    snapshot.tracks.push(track);
    let mut clip = snapshot.pattern_clips[0].clone();
    clip.id = "pcl_b".into();
    clip.track_id = "trk_b".into();
    snapshot.pattern_clips.push(clip);
    let mut channel = snapshot.channels[0].clone();
    channel.id = "chn_b".into();
    snapshot.channels.push(channel);
    for (channel, version) in snapshot.channels.iter_mut().zip(versions) {
        channel.level = 0.25;
        channel.effect_chain.push(EffectRef {
            instance_id: None,
            plugin_id: "fixture.gain".into(),
            plugin_version: version.into(),
            parameters: BTreeMap::new(),
            resources: None,
            state: None,
            bypass: None,
            mix: None,
        });
    }
    snapshot
}

/// File bytes and peak level of each track.
fn stems(
    engine: &Engine,
    snapshot: &ProjectSnapshot,
    path: &Path,
) -> BTreeMap<String, (Vec<u8>, f64)> {
    let mut options = RenderOptions::new(path);
    options.stems = StemMode::Tracks;
    engine
        .render_audio(snapshot, &options, None)
        .unwrap()
        .files
        .into_iter()
        .filter_map(|file| {
            let bytes = std::fs::read(&file.path).unwrap();
            Some((file.stem?, (bytes, file.peak_dbfs)))
        })
        .collect()
}

#[test]
fn upgrading_one_track_leaves_the_track_on_the_earlier_version_bit_identical() {
    let dir = common::temp_dir("plugin-versions");
    let old = package(&dir, "fixture.gain", "1.0.0", "1.0f");
    let new = package(&dir, "fixture.gain", "2.0.0", "0.5f");

    let mut before = common::simulated_engine();
    before.register_oxp(&old).unwrap();
    let original = stems(
        &before,
        &project(["1.0.0", "1.0.0"]),
        &dir.join("before.wav"),
    );

    let mut both = common::simulated_engine();
    both.register_oxp(&old).unwrap();
    both.register_oxp(&new).unwrap();
    let mixed = stems(&both, &project(["1.0.0", "2.0.0"]), &dir.join("mixed.wav"));

    assert!(original["trk_a"].1 > -60.0);
    assert!(
        mixed["trk_a"].0 == original["trk_a"].0,
        "the finished track changed"
    );
    let change = mixed["trk_b"].1 - original["trk_b"].1;
    assert!(
        (change + 6.0206).abs() < 0.01,
        "upgraded track moved {change} dB"
    );

    // A missing version says which ones the project does have.
    let missing = both.compile(&project(["1.0.0", "3.0.0"])).unwrap_err();
    assert_eq!(missing.code, codes::INVALID_PROJECT);
    assert!(
        missing.message.contains("1.0.0, 2.0.0"),
        "{}",
        missing.message
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_built_in_reserves_its_own_version_and_leaves_earlier_ones_available() {
    let dir = common::temp_dir("plugin-builtin-version");
    let mut engine = common::simulated_engine();
    let earlier = package(&dir, "oxitone.delay", "0.9.0", "1.0f");
    engine.register_oxp(&earlier).unwrap();
    assert!(engine.plugin_info("oxitone.delay", "0.9.0").is_ok());
    assert!(engine.plugin_info("oxitone.delay", "1.0.0").is_ok());
    let taken = package(&dir, "oxitone.delay", "1.0.0", "1.0f");
    let error = engine.register_oxp(&taken).unwrap_err();
    assert_eq!(error.code, codes::PLUGIN_MANIFEST_MISMATCH);
    std::fs::remove_dir_all(&dir).unwrap();
}
