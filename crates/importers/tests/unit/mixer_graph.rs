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
            sends: vec![
                ImportedSend {
                    target_bus_index: 0,
                    ratio: 1.0,
                    sidechain: false,
                    pre_fader: false,
                },
                ImportedSend {
                    target_bus_index: 2,
                    ratio: 0.0,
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
            sends: vec![
                ImportedSend {
                    target_bus_index: 0,
                    ratio: 1.0,
                    sidechain: false,
                    pre_fader: false,
                },
                // Deliberate feedback loop back to Kick (1)
                ImportedSend {
                    target_bus_index: 1,
                    ratio: 0.5,
                    sidechain: false,
                    pre_fader: false,
                },
            ],
            fx_slots: Vec::new(),
        },
    ]);

    let mut diag = DiagnosticCollector::new();
    let mapped = map_mixer(&project, false, &mut diag);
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
