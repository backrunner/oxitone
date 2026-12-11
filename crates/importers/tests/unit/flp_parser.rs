use super::*;
use crate::flp::automation::{LINK_TARGET_CHANNEL_VOL, LINK_TARGET_TEMPO};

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

#[test]
fn parses_fl20_channels_notes_mixer_and_automation() {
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

    let mut auto_bytes = Vec::new();
    auto_bytes.extend_from_slice(&1u32.to_le_bytes());
    auto_bytes.extend_from_slice(&2u32.to_le_bytes());
    auto_bytes.extend_from_slice(&0.0f32.to_le_bytes());
    auto_bytes.extend_from_slice(&1.0f32.to_le_bytes());
    // Point 0 at beat 0, val 0.4, linear
    auto_bytes.extend_from_slice(&0.0f64.to_le_bytes());
    auto_bytes.extend_from_slice(&0.4f64.to_le_bytes());
    auto_bytes.extend_from_slice(&0.0f32.to_le_bytes());
    auto_bytes.extend_from_slice(&0u32.to_le_bytes());
    // Point 1 at beat +4, val 0.6, hold
    auto_bytes.extend_from_slice(&4.0f64.to_le_bytes());
    auto_bytes.extend_from_slice(&0.6f64.to_le_bytes());
    auto_bytes.extend_from_slice(&0.0f32.to_le_bytes());
    auto_bytes.extend_from_slice(&2u32.to_le_bytes());
    push_data(&mut dt, EV_AUTOMATION_DATA, &auto_bytes);

    let mut links = Vec::new();
    links.extend_from_slice(&1u16.to_le_bytes());
    links.extend_from_slice(&0u16.to_le_bytes());
    links.extend_from_slice(&LINK_TARGET_TEMPO.to_le_bytes());
    links.extend_from_slice(&0u32.to_le_bytes());
    // Also link channel 2 (unused) to verify multi-record decoding
    links.extend_from_slice(&2u16.to_le_bytes());
    links.extend_from_slice(&0u16.to_le_bytes());
    links.extend_from_slice(&LINK_TARGET_CHANNEL_VOL.to_le_bytes());
    links.extend_from_slice(&0u32.to_le_bytes());
    push_data(&mut dt, EV_AUTOMATION_LINK, &links);

    // Pattern 1 with 1 normal note + 1 slide note (which should be counted and skipped)
    dt.push(EV_NEW_PAT);
    dt.extend_from_slice(&1u16.to_le_bytes());
    push_data(&mut dt, EV_PAT_NAME, &utf16z("Main Riff"));
    let mut notes = Vec::new();
    // Normal note: pos=0, flags=0, rack=0, dur=96, key=60, vel=110
    notes.extend_from_slice(&0u32.to_le_bytes());
    notes.extend_from_slice(&0u16.to_le_bytes());
    notes.extend_from_slice(&0u16.to_le_bytes());
    notes.extend_from_slice(&96u32.to_le_bytes());
    notes.extend_from_slice(&60u16.to_le_bytes());
    notes.extend_from_slice(&0u16.to_le_bytes());
    notes.extend_from_slice(&[120, 0, 64, 0, 64, 110, 128, 128]);
    // Slide note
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
    assert_eq!(parsed.channels.len(), 2);
    assert_eq!(parsed.slide_note_count, 1);
    assert_eq!(parsed.patterns[&1].notes.len(), 1);
    assert_eq!(parsed.patterns[&1].notes[0].key, 60);
    assert_eq!(parsed.automation_clips[&1].points.len(), 2);
    assert_eq!(parsed.automation_links.len(), 2);
}
