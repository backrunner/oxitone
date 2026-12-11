use super::*;

fn wrap_flp(ppq: u16, dt: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"FLhd");
    out.extend_from_slice(&6u32.to_le_bytes());
    out.extend_from_slice(&0i16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&ppq.to_le_bytes());
    out.extend_from_slice(b"FLdt");
    out.extend_from_slice(&(dt.len() as u32).to_le_bytes());
    out.extend_from_slice(dt);
    out
}

#[test]
fn decodes_all_four_tlv_tiers_and_multibyte_varint() {
    let payload = vec![0x42u8; 200];
    let mut dt = Vec::new();
    dt.extend_from_slice(&[21, 4]); // Byte event
    dt.extend_from_slice(&[64, 0x02, 0x00]); // Word event
    dt.extend_from_slice(&[156]);
    dt.extend_from_slice(&128_500u32.to_le_bytes()); // Dword event
    dt.push(194); // Data event, varint(200) = [0xC8, 0x01]
    dt.extend_from_slice(&[0xC8, 0x01]);
    dt.extend_from_slice(&payload);

    let bytes = wrap_flp(96, &dt);
    let (hdr, body) = parse_container(&bytes).unwrap();
    assert_eq!(hdr.ppq, 96);
    let events = decode_events(body).unwrap();
    assert_eq!(events.len(), 4);
    assert_eq!(
        events[0],
        FlpEvent {
            id: 21,
            value: EventValue::Byte(4)
        }
    );
    assert_eq!(
        events[1],
        FlpEvent {
            id: 64,
            value: EventValue::Word(2)
        }
    );
    assert_eq!(
        events[2],
        FlpEvent {
            id: 156,
            value: EventValue::Dword(128_500)
        }
    );
    assert_eq!(
        events[3],
        FlpEvent {
            id: 194,
            value: EventValue::Data(&payload)
        }
    );
}

#[test]
fn decodes_utf16le_and_ansi_strings() {
    let utf16: Vec<u8> = "Lead Synth\0"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    assert_eq!(decode_flp_text(&utf16, true), "Lead Synth");
    assert_eq!(decode_flp_text(b"Classic Bass\0", false), "Classic Bass");
    assert_eq!(parse_fl_version("21.2.3.4004"), Some((21, 2)));
}

#[test]
fn rejects_corrupt_header_and_truncated_varint() {
    assert_eq!(
        parse_container(b"NOT_FLP_DATA_AT_ALL_0000")
            .unwrap_err()
            .code,
        codes::INVALID_PROJECT
    );
    let zero_ppq = wrap_flp(0, &[]);
    assert_eq!(
        parse_container(&zero_ppq).unwrap_err().code,
        codes::INVALID_PROJECT
    );
    let bad_varint = wrap_flp(96, &[194, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01]);
    let (_, body) = parse_container(&bad_varint).unwrap();
    assert_eq!(
        decode_events(body).unwrap_err().code,
        codes::INVALID_PROJECT
    );
}
