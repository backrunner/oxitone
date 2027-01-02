use super::*;
use crate::flp::automation::{pack_channel_param, LINK_TARGET_TEMPO};
use crate::flp::wrapper::{com_guid_to_canonical_vst3_hex, parse_fruity_wrapper};

fn push_varint(buf: &mut Vec<u8>, mut n: usize) {
    loop {
        let mut b = (n & 0x7F) as u8;
        n >>= 7;
        if n != 0 {
            b |= 0x80;
        }
        buf.push(b);
        if n == 0 {
            break;
        }
    }
}

fn push_data(buf: &mut Vec<u8>, id: u8, payload: &[u8]) {
    buf.push(id);
    push_varint(buf, payload.len());
    buf.extend_from_slice(payload);
}

fn utf16z(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect()
}

fn wrap(ppq: u16, dt: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"FLhd");
    out.extend_from_slice(&6u32.to_le_bytes());
    out.extend_from_slice(&0i16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&ppq.to_le_bytes());
    out.extend_from_slice(b"FLdt");
    out.extend_from_slice(&(dt.len() as u32).to_le_bytes());
    out.extend_from_slice(dt);
    out
}

fn make_real_ev234(points: &[(f64, f64, f32, u8)]) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&1u32.to_le_bytes()); // version
    b.extend_from_slice(&64u32.to_le_bytes());
    b.push(0); // flags byte at offset 8
    b.extend_from_slice(&4u32.to_le_bytes());
    b.extend_from_slice(&3u32.to_le_bytes());
    b.extend_from_slice(&(points.len() as u32).to_le_bytes()); // count @ offset 17
    for (index, &(delta, val, tension, mode)) in points.iter().enumerate() {
        b.extend_from_slice(&delta.to_le_bytes());
        b.extend_from_slice(&val.to_le_bytes());
        b.extend_from_slice(&tension.to_le_bytes());
        let tension_sign = if index == 0 { 0 } else { 2 };
        b.extend_from_slice(&[mode, 0, 0, tension_sign]);
    }
    b.extend_from_slice(&[0u8; 112]); // FL 112-byte envelope footer
    b
}

fn make_real_ev227(ch_idx: u16, param_id: u32) -> Vec<u8> {
    let mut b = vec![0u8; 20];
    b[2..4].copy_from_slice(&ch_idx.to_le_bytes());
    b[8..12].copy_from_slice(&param_id.to_le_bytes());
    b
}

#[test]
fn parses_fl20_channels_notes_mixer_fx_layers_and_automation() {
    let mut dt = Vec::new();
    push_data(&mut dt, EV_VERSION, b"21.2.3.4004\0");
    push_data(&mut dt, EV_TITLE, &utf16z("Neon Pulse"));
    dt.push(EV_FINE_TEMPO);
    dt.extend_from_slice(&128_500u32.to_le_bytes());
    dt.extend_from_slice(&[EV_TIME_SIG_NUM, 3, EV_TIME_SIG_DEN, 4]);

    // Channel 0: Synth on Insert 1
    dt.push(EV_NEW_CHAN);
    dt.extend_from_slice(&0u16.to_le_bytes());
    dt.extend_from_slice(&[EV_CHAN_TYPE, CHAN_TYPE_GENERATOR, EV_MIX_SLICE_NUM, 1]);
    push_data(&mut dt, EV_DEF_PLUGIN_NAME, &utf16z("3x Osc"));
    push_data(&mut dt, EV_DISPLAY_NAME, &utf16z("Lead Synth"));

    // Channel 1: Automation clip targeting Tempo
    dt.push(EV_NEW_CHAN);
    dt.extend_from_slice(&1u16.to_le_bytes());
    dt.extend_from_slice(&[EV_CHAN_TYPE, CHAN_TYPE_AUTOMATION]);
    push_data(&mut dt, EV_DISPLAY_NAME, &utf16z("Tempo Ramp"));
    push_data(
        &mut dt,
        EV_AUTOMATION_CHANNELS,
        &make_real_ev234(&[(0.0, 0.4, 0.0, 0), (4.0, 0.6, 0.0, 0), (1.0, 0.2, 0.0, 2)]),
    );

    // Channel 2: Layer controlling Channel 0
    dt.push(EV_NEW_CHAN);
    dt.extend_from_slice(&2u16.to_le_bytes());
    dt.extend_from_slice(&[EV_CHAN_TYPE, CHAN_TYPE_LAYER]);
    dt.push(EV_LAYER_CHILD);
    dt.extend_from_slice(&0u16.to_le_bytes());

    // Real 20-byte `ev 227` automation links
    push_data(
        &mut dt,
        EV_AUTOMATION_LINK,
        &make_real_ev227(1, LINK_TARGET_TEMPO),
    );
    push_data(
        &mut dt,
        EV_AUTOMATION_LINK,
        &make_real_ev227(2, pack_channel_param(0, 0)),
    );

    // Real mixer sequence: ev 204 -> ev 236 (flags) -> ev 201 + ev 213 + ev 98 (slot) -> ev 235 (routing)
    let enabled_flags = {
        let mut f = [0u8; 12];
        f[4..8].copy_from_slice(&0x004Cu32.to_le_bytes());
        f
    };
    push_data(&mut dt, EV_INSERT_NAME, &utf16z("Master"));
    push_data(&mut dt, EV_INSERT_FLAGS, &enabled_flags);
    push_data(&mut dt, EV_INSERT_ROUTING, &[0u8, 0]);

    push_data(&mut dt, EV_INSERT_NAME, &utf16z("Lead Bus"));
    push_data(&mut dt, EV_INSERT_FLAGS, &enabled_flags);
    push_data(&mut dt, EV_DEF_PLUGIN_NAME, &utf16z("Fruity Balance"));
    push_data(&mut dt, EV_PLUGIN_PARAMS, &[0, 0, 0, 0, 0, 1, 0, 0]);
    dt.push(EV_FX_SLOT_NUM);
    dt.extend_from_slice(&0u16.to_le_bytes());
    push_data(&mut dt, EV_INSERT_ROUTING, &[1u8, 0]);

    // Pattern 1 with 1 normal note + 1 slide note
    dt.push(EV_NEW_PAT);
    dt.extend_from_slice(&1u16.to_le_bytes());
    push_data(&mut dt, EV_PAT_NAME, &utf16z("Main Riff"));
    let mut notes = Vec::new();
    notes.extend_from_slice(&0u32.to_le_bytes());
    notes.extend_from_slice(&0u16.to_le_bytes());
    notes.extend_from_slice(&0u16.to_le_bytes());
    notes.extend_from_slice(&96u32.to_le_bytes());
    notes.extend_from_slice(&60u16.to_le_bytes());
    notes.extend_from_slice(&0u16.to_le_bytes());
    notes.extend_from_slice(&[120, 0, 64, 0, 64, 110, 128, 128]);
    notes.extend_from_slice(&96u32.to_le_bytes());
    notes.extend_from_slice(&NOTE_FLAG_SLIDE.to_le_bytes());
    notes.extend_from_slice(&0u16.to_le_bytes());
    notes.extend_from_slice(&96u32.to_le_bytes());
    notes.extend_from_slice(&67u16.to_le_bytes());
    notes.extend_from_slice(&0u16.to_le_bytes());
    notes.extend_from_slice(&[120, 0, 64, 0, 64, 100, 128, 128]);
    push_data(&mut dt, EV_PATTERN_NOTES, &notes);

    let parsed = parse_flp_bytes(&wrap(96, &dt)).unwrap();
    assert_eq!(parsed.title.as_deref(), Some("Neon Pulse"));
    assert!((parsed.bpm - 128.5).abs() < 1e-6);
    assert_eq!(parsed.time_sig_num, Some(3));
    assert_eq!(parsed.time_sig_den, Some(4));
    assert_eq!(parsed.channels.len(), 3);
    assert_eq!(parsed.channels[&2].layer_children, vec![0]);
    assert_eq!(parsed.mixer_inserts[&1].fx_slots.len(), 1);
    assert_eq!(
        parsed.mixer_inserts[&1].fx_slots[0].plugin_name,
        "Fruity Balance"
    );
    assert_eq!(parsed.mixer_inserts[&1].routed_to, vec![0]);
    assert_eq!(parsed.slide_note_count, 1);
    assert_eq!(parsed.patterns[&1].notes.len(), 1);
    let modes: Vec<u8> = parsed.automation_clips[&1]
        .points
        .iter()
        .map(|point| point.mode)
        .collect();
    assert_eq!(modes, [0, 0, 2]);
    assert_eq!(parsed.automation_links.len(), 2);
}

#[test]
fn parses_fl25_fl26_ev172_one_byte_ev97_and_fruity_wrapper_vst3() {
    let mut dt = Vec::new();
    push_data(&mut dt, EV_VERSION, b"26.1.7.5419\0");
    // FL 25/26 1-byte EV_FL25_META (172) followed by byte event 1 and UTF-16 banner (0xC0)
    dt.extend_from_slice(&[EV_FL25_META, 0x01, 0x01, 0x00]);
    push_data(&mut dt, EV_CHAN_NAME, &utf16z("FL Studio 26.1.7.5419"));
    dt.push(EV_FINE_TEMPO);
    dt.extend_from_slice(&140_000u32.to_le_bytes());
    // Second FL 26 EV_FL25_META followed by byte events before Pattern 1 notes
    dt.extend_from_slice(&[EV_FL25_META, 0x00, 0x01, 0x00, 0x00, 0x00]);
    dt.push(EV_NEW_PAT);
    dt.extend_from_slice(&1u16.to_le_bytes());
    let mut note = [0u8; 24];
    note[8..12].copy_from_slice(&48u32.to_le_bytes());
    note[12..14].copy_from_slice(&60u16.to_le_bytes());
    note[21] = 110;
    push_data(&mut dt, EV_PATTERN_NOTES, &note);
    // Channel 0 with per-channel event 97 = 128 must NOT inject a phantom step-dot note
    dt.push(EV_NEW_CHAN);
    dt.extend_from_slice(&0u16.to_le_bytes());
    dt.push(97);
    dt.extend_from_slice(&128u16.to_le_bytes());

    let parsed = parse_flp_bytes(&wrap(96, &dt)).unwrap();
    assert_eq!(parsed.version_tuple, Some((26, 1)));
    assert!((parsed.bpm - 140.0).abs() < 1e-6);
    assert_eq!(parsed.patterns[&1].notes.len(), 1);
    assert!(parsed.patterns[&1].step_dots.is_empty());

    // Verify Fruity Wrapper VST3 GUID COM->canonical conversion + component/controller extraction
    let raw_guid = *b"XTSVsfsXerum\0\0\0\0";
    assert_eq!(
        com_guid_to_canonical_vst3_hex(&raw_guid),
        "56535458667358736572756D00000000"
    );

    let mut wrapper = Vec::new();
    wrapper.extend_from_slice(&12u32.to_le_bytes()); // wrapper version
                                                     // Chunk 50: VST3 Synth (8)
    wrapper.extend_from_slice(&50u32.to_le_bytes());
    wrapper.extend_from_slice(&4u64.to_le_bytes());
    wrapper.extend_from_slice(&8u32.to_le_bytes());
    // Chunk 52: 16B GUID
    wrapper.extend_from_slice(&52u32.to_le_bytes());
    wrapper.extend_from_slice(&16u64.to_le_bytes());
    wrapper.extend_from_slice(&raw_guid);
    // Chunk 54: Name
    wrapper.extend_from_slice(&54u32.to_le_bytes());
    wrapper.extend_from_slice(&5u64.to_le_bytes());
    wrapper.extend_from_slice(b"Serum");
    // Chunk 53: State subchunks (sub 3 = component, sub 4 = controller)
    let mut state = Vec::new();
    state.extend_from_slice(&1u32.to_le_bytes());
    state.extend_from_slice(&3u32.to_le_bytes());
    state.extend_from_slice(&4u64.to_le_bytes());
    state.extend_from_slice(b"COMP");
    state.extend_from_slice(&4u32.to_le_bytes());
    state.extend_from_slice(&4u64.to_le_bytes());
    state.extend_from_slice(b"CTRL");
    wrapper.extend_from_slice(&53u32.to_le_bytes());
    wrapper.extend_from_slice(&(state.len() as u64).to_le_bytes());
    wrapper.extend_from_slice(&state);

    let ext = parse_fruity_wrapper(&wrapper).expect("wrapper should parse");
    assert_eq!(ext.name.as_deref(), Some("Serum"));
    assert_eq!(
        ext.vst3_class_id.as_deref(),
        Some("56535458667358736572756D00000000")
    );
    assert_eq!(
        ext.vst3_component_state.as_deref(),
        Some(b"COMP".as_slice())
    );
    assert_eq!(
        ext.vst3_controller_state.as_deref(),
        Some(b"CTRL".as_slice())
    );
}
