use super::*;
use crate::ir::{ImportedProject, ImportedSend};
use std::collections::BTreeMap;

fn empty_project(buses: Vec<ImportedMixerBus>) -> ImportedProject {
    ImportedProject {
        source_format: "flp".into(),
        source_version: Some("21.0".into()),
        name: Some("Mix Test".into()),
        bpm: 128.0,
        time_signature: (4, 4),
        sample_rate: 48_000,
        seed: 1,
        markers: Vec::new(),
        mixer_buses: buses,
        channels: Vec::new(),
        patterns: Vec::new(),
        tracks: Vec::new(),
        automation_lanes: Vec::new(),
        embedded_assets: BTreeMap::new(),
        source_base_dir: None,
    }
}

#[test]
fn sidechain_maps_to_unity_detector_gain_and_cycles_are_broken() {
    let project = empty_project(vec![
        ImportedMixerBus {
            source_index: 1,
            name: Some("Kick".into()),
            level: 1.0,
            balance: 0.0,
            mute: false,
            solo: false,
            has_explicit_routing: true,
            sends: vec![
                ImportedSend {
                    target_bus_index: 0,
                    gain: 1.0,
                    sidechain: false,
                    pre_fader: false,
                },
                ImportedSend {
                    target_bus_index: 2,
                    gain: 0.0,
                    sidechain: true,
                    pre_fader: false,
                },
            ],
            fx_slots: Vec::new(),
        },
        ImportedMixerBus {
            source_index: 2,
            name: Some("Bass".into()),
            level: 0.85,
            balance: 0.0,
            mute: false,
            solo: false,
            has_explicit_routing: true,
            sends: vec![
                ImportedSend {
                    target_bus_index: 0,
                    gain: 1.0,
                    sidechain: false,
                    pre_fader: false,
                },
                // Deliberate feedback loop back to Kick (1)
                ImportedSend {
                    target_bus_index: 1,
                    gain: 0.5,
                    sidechain: false,
                    pre_fader: false,
                },
            ],
            fx_slots: Vec::new(),
        },
    ]);

    let mut diag = DiagnosticCollector::new();
    let opts = ImportOptions::new("in.flp", "out");
    let mapped = map_mixer(&project, &opts, &mut diag);
    let kick = mapped.buses.iter().find(|b| b.id == "mix_001").unwrap();
    let bass = mapped.buses.iter().find(|b| b.id == "mix_002").unwrap();

    assert_eq!(kick.sends.len(), 1);
    assert_eq!(kick.sends[0].destination_id, "mix_002");
    assert_eq!(kick.sends[0].sidechain, Some(true));
    assert!((kick.sends[0].ratio - 1.0).abs() < 1e-9);
    // Cycle back-edge Bass -> Kick must have been broken.
    assert!(bass.sends.is_empty());
    assert!(diag
        .items()
        .iter()
        .any(|d| d.code == "IMPORT_MIXER_CYCLE_BROKEN"));
}

#[test]
fn explicit_empty_routing_disconnects_master_send() {
    let project = empty_project(vec![ImportedMixerBus {
        source_index: 5,
        name: Some("No routes".into()),
        level: 1.0,
        balance: 0.0,
        mute: false,
        solo: false,
        has_explicit_routing: true,
        sends: Vec::new(),
        fx_slots: Vec::new(),
    }]);

    let mut diag = DiagnosticCollector::new();
    let opts = ImportOptions::new("in.flp", "out");
    let mapped = map_mixer(&project, &opts, &mut diag);
    let bus = mapped.buses.iter().find(|b| b.id == "mix_005").unwrap();
    assert_eq!(bus.master_send_ratio, Some(0.0));
    assert!(bus.sends.is_empty());
}

#[test]
fn extreme_3xosc_detune_and_unrouted_mixer_send_automation_do_not_panic_or_break() {
    use crate::ir::{
        ImportedAutomationClip, ImportedAutomationLane, ImportedAutomationPoint,
        ImportedAutomationTarget, ImportedChannel, ImportedChannelKind, ImportedCurveMode,
        ImportedTrack,
    };
    use crate::mapper::plugins::fl_instruments::map_fl_instrument;
    use oxitone_core::Beat;

    // 3x Osc state with i32::MIN detune must clamp safely instead of panicking on i32::abs()
    let mut vals = [0i32; 23];
    vals[6] = i32::MIN;
    vals[7] = 128;
    vals[13] = i32::MIN;
    let raw_3x: Vec<u8> = vals.iter().flat_map(|v| v.to_le_bytes()).collect();
    let ch = ImportedChannel {
        source_index: 0,
        name: "3x Osc".into(),
        kind: ImportedChannelKind::Synth,
        plugin_name: Some("3x Osc".into()),
        raw_plugin_state: Some(raw_3x),
        external_plugin: None,
        sample_path: None,
        root_key: 60,
        level: 1.0,
        pan: 0.0,
        mute: false,
        mixer_bus_index: 0,
    };
    let mapped_inst = map_fl_instrument(&ch);
    assert_eq!(
        mapped_inst.instrument.parameters.get("oscA.detune"),
        Some(&100.0)
    );

    // Automation targeting Master send (invalid) or nonexistent Insert 1 -> Insert 2 send must warn, not emit invalid target
    let mut project = empty_project(vec![ImportedMixerBus {
        source_index: 1,
        name: Some("Bus 1".into()),
        level: 1.0,
        balance: 0.0,
        mute: false,
        solo: false,
        has_explicit_routing: true,
        sends: vec![ImportedSend {
            target_bus_index: 0,
            gain: 1.0,
            sidechain: false,
            pre_fader: false,
        }],
        fx_slots: Vec::new(),
    }]);
    project.automation_lanes.push(ImportedAutomationLane {
        source_channel_index: 0,
        name: "Master Send".into(),
        target: ImportedAutomationTarget::MixerSend {
            source_bus: 0,
            target_bus: 0,
        },
        points: vec![ImportedAutomationPoint {
            beat: Beat::ZERO,
            value: 0.5,
            mode: ImportedCurveMode::Linear,
        }],
        min_value: 0.0,
        max_value: 1.0,
        fader: None,
    });
    project.automation_lanes.push(ImportedAutomationLane {
        source_channel_index: 1,
        name: "Missing Send".into(),
        target: ImportedAutomationTarget::MixerSend {
            source_bus: 1,
            target_bus: 2,
        },
        points: vec![ImportedAutomationPoint {
            beat: Beat::ZERO,
            value: 0.5,
            mode: ImportedCurveMode::Linear,
        }],
        min_value: 0.0,
        max_value: 1.0,
        fader: None,
    });
    project.tracks.push(ImportedTrack {
        source_index: 0,
        name: None,
        mute: false,
        pattern_clips: Vec::new(),
        sample_clips: Vec::new(),
        automation_clips: vec![
            ImportedAutomationClip {
                automation_channel_index: 0,
                start_beat: Beat::ZERO,
                duration_beats: Beat::new(4, 1).unwrap(),
                source_offset_beats: None,
                enabled: true,
            },
            ImportedAutomationClip {
                automation_channel_index: 1,
                start_beat: Beat::ZERO,
                duration_beats: Beat::new(4, 1).unwrap(),
                source_offset_beats: None,
                enabled: true,
            },
        ],
    });

    let mut diag = DiagnosticCollector::new();
    let opts = ImportOptions::new("in.flp", "out");
    let mixer = map_mixer(&project, &opts, &mut diag);
    let mut track_ids = BTreeMap::new();
    track_ids.insert(0, "trk_001".into());
    let auto = crate::mapper::automation::map_automation(
        &project,
        "prj_imported",
        &BTreeMap::new(),
        &mixer.bus_ids,
        &mixer.buses,
        &track_ids,
        &mut diag,
    )
    .unwrap();
    assert!(auto.lanes.is_empty());
    assert_eq!(
        diag.items()
            .iter()
            .filter(|d| d.code == "IMPORT_AUTOMATION_TARGET_UNMAPPED")
            .count(),
        2
    );
}
