//! FL Studio mixer send levels and their automation.

#[allow(dead_code)]
mod common;

use common::clips_flp::{automation_points, close, import, push_item, Point, PPQ};
use common::{make_ev227, make_insert_flags, push_data, utf16z, wrap_flp};
use oxitone_core::wire::{ProjectSnapshot, SendSpec};
use oxitone_importers::flp::automation::pack_mixer_param;
use oxitone_importers::flp::event_ids::*;
use oxitone_importers::ImportReport;
use oxitone_transport::{CompiledAutomation, EvalContext};

/// How one FL version stores mixer parameters and Playlist clips.
#[derive(Clone, Copy)]
struct Format {
    version: &'static [u8],
    insert_base: u16,
    send_base: u16,
    clip_size: usize,
}

const FL20: Format = Format {
    version: b"20.9.2.2907\0",
    insert_base: MIXER_HI_BASE_FL20,
    send_base: MIXER_LO_SEND_BASE,
    clip_size: 32,
};
const FL25: Format = Format {
    version: b"25.2.4.4960\0",
    insert_base: MIXER_HI_BASE_FL25,
    send_base: MIXER_LO_SEND_BASE_FL25,
    clip_size: 80,
};

/// A synth on insert 1, which feeds the master and insert 2 at `level`, optionally automated.
fn song(format: Format, level: i32, points: &[Point]) -> (ProjectSnapshot, ImportReport) {
    let send = pack_mixer_param(format.insert_base, 1, 0, format.send_base + 2);
    let mut dt = Vec::new();
    push_data(&mut dt, EV_VERSION, format.version);
    dt.push(EV_FINE_TEMPO);
    dt.extend_from_slice(&120_000u32.to_le_bytes());
    push_data(&mut dt, EV_AUTOMATION_LINK, &make_ev227(1, send));
    dt.extend_from_slice(&[EV_NEW_CHAN, 0, 0, EV_CHAN_TYPE, CHAN_TYPE_GENERATOR]);
    push_data(&mut dt, EV_DEF_PLUGIN_NAME, &utf16z("3x Osc"));
    dt.extend_from_slice(&[EV_MIX_SLICE_NUM, 1]);
    dt.extend_from_slice(&[EV_NEW_CHAN, 1, 0, EV_CHAN_TYPE, CHAN_TYPE_AUTOMATION]);
    push_data(&mut dt, EV_AUTOMATION_CHANNELS, &automation_points(points));
    dt.extend_from_slice(&[EV_NEW_ARRANGEMENT, 0, 0]);
    let mut items = Vec::new();
    if !points.is_empty() {
        push_item(&mut items, format.clip_size, 1, 0, 768, None);
    }
    push_data(&mut dt, EV_PLAYLIST_ITEMS, &items);
    let mut record = [0u8; 12];
    record[4..8].copy_from_slice(&send.to_le_bytes());
    record[8..12].copy_from_slice(&level.to_le_bytes());
    push_data(&mut dt, EV_INIT_EVENTS, &record);
    for (name, routes) in [
        ("Master", [0u8, 0, 0]),
        ("Lead", [1, 0, 1]),
        ("Verb", [1, 0, 0]),
    ] {
        push_data(&mut dt, EV_INSERT_NAME, &utf16z(name));
        push_data(&mut dt, EV_INSERT_FLAGS, &make_insert_flags(0x004C));
        push_data(&mut dt, EV_INSERT_ROUTING, &routes);
    }
    import(&wrap_flp(PPQ, &dt))
}

fn send(snapshot: &ProjectSnapshot) -> &SendSpec {
    let lead = snapshot.mixer_channels.iter().find(|m| m.id == "mix_001");
    &lead.unwrap().sends[0]
}

fn db(gain: f64) -> f64 {
    20.0 * gain.log10()
}

#[test]
fn send_levels_follow_the_fader_curve() {
    for format in [FL20, FL25] {
        let (snapshot, _) = song(format, 9_600, &[]);
        // 75% on the knob is -6 dB.
        close(db(send(&snapshot).ratio), -6.0, 0.06);
        assert_eq!(send(&snapshot).sidechain, None);
    }
}

#[test]
fn a_send_at_zero_is_a_sidechain() {
    for format in [FL20, FL25] {
        let (snapshot, _) = song(format, 0, &[]);
        assert_eq!(send(&snapshot).sidechain, Some(true));
    }
}

#[test]
fn a_boosted_send_stops_at_unity_with_a_warning() {
    let (snapshot, report) = song(FL20, 16_000, &[]);
    assert_eq!(send(&snapshot).ratio, 1.0);
    assert!(report.warning_counts.contains_key("IMPORT_SEND_CLAMPED"));
}

#[test]
fn automated_sends_play_at_the_knob_level() {
    for format in [FL20, FL25] {
        // 0.6 of the control is 75% on the knob; 0.8 is 100%. The top boosts past unity.
        let points = [(0.0, 0.6, 0.0, 0), (4.0, 0.8, 0.0, 0), (4.0, 1.0, 0.0, 0)];
        // The knob was left at zero, which alone would make this a sidechain.
        let (snapshot, report) = song(format, 0, &points);
        assert_eq!(send(&snapshot).sidechain, None);
        assert_eq!(
            snapshot.automation[0].target.parameter_id,
            "send.mix_002.ratio"
        );
        let lane = CompiledAutomation::compile(&snapshot.automation[0].source, 0).unwrap();
        let ratio = |beat: f64| lane.value_at(beat, &EvalContext::default());
        close(db(ratio(0.0)), -6.0, 0.06);
        let halfway = (11f64.powf(0.875) - 1.0) / 10.0;
        close(ratio(2.0), halfway, 0.0012 * halfway);
        for beat in [4.0, 4.5, 6.0, 8.0] {
            close(ratio(beat), 1.0, 1e-6);
        }
        assert!(report.warning_counts.contains_key("IMPORT_SEND_CLAMPED"));
    }
}
