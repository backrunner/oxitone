//! Minimal FLP in a deflated ZIP for the offline CLI integration test.
use crc32fast::Hasher as Crc32;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use std::io::Write;

pub(super) fn project_archive() -> Vec<u8> {
    zip_single("smoke.flp", &minimal_flp_bytes())
}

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

fn minimal_flp_bytes() -> Vec<u8> {
    let mut dt = Vec::new();
    push_data(&mut dt, 199, b"21.0.0\0");
    let title: Vec<u8> = "CLI Smoke\0"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    push_data(&mut dt, 194, &title);
    dt.push(156);
    dt.extend_from_slice(&120_000u32.to_le_bytes());

    // Channel 0: synth
    dt.push(64);
    dt.extend_from_slice(&0u16.to_le_bytes());
    dt.extend_from_slice(&[21, 2]);
    // Pattern 1 with 1 note (C5, beat 0, 1 beat)
    dt.push(65);
    dt.extend_from_slice(&1u16.to_le_bytes());
    let mut note = Vec::new();
    note.extend_from_slice(&0u32.to_le_bytes());
    note.extend_from_slice(&0u16.to_le_bytes());
    note.extend_from_slice(&0u16.to_le_bytes());
    note.extend_from_slice(&96u32.to_le_bytes());
    note.extend_from_slice(&60u16.to_le_bytes());
    note.extend_from_slice(&0u16.to_le_bytes());
    note.extend_from_slice(&[120, 0, 64, 0, 64, 110, 128, 128]);
    push_data(&mut dt, 224, &note);

    let mut out = Vec::new();
    out.extend_from_slice(b"FLhd");
    out.extend_from_slice(&6u32.to_le_bytes());
    out.extend_from_slice(&0i16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&96u16.to_le_bytes());
    out.extend_from_slice(b"FLdt");
    out.extend_from_slice(&(dt.len() as u32).to_le_bytes());
    out.extend_from_slice(&dt);
    out
}

fn zip_single(name: &str, data: &[u8]) -> Vec<u8> {
    let mut crc = Crc32::new();
    crc.update(data);
    let crc_val = crc.finalize();
    let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
    enc.write_all(data).unwrap();
    let comp = enc.finish().unwrap();
    let nb = name.as_bytes();

    let mut out = Vec::new();
    out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
    out.extend_from_slice(&20u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&8u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&crc_val.to_le_bytes());
    out.extend_from_slice(&(comp.len() as u32).to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(nb);
    out.extend_from_slice(&comp);

    let cd_offset = out.len() as u32;
    let mut cd = Vec::new();
    cd.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
    cd.extend_from_slice(&((3u16 << 8) | 20).to_le_bytes());
    cd.extend_from_slice(&20u16.to_le_bytes());
    cd.extend_from_slice(&0u16.to_le_bytes());
    cd.extend_from_slice(&8u16.to_le_bytes());
    cd.extend_from_slice(&0u32.to_le_bytes());
    cd.extend_from_slice(&crc_val.to_le_bytes());
    cd.extend_from_slice(&(comp.len() as u32).to_le_bytes());
    cd.extend_from_slice(&(data.len() as u32).to_le_bytes());
    cd.extend_from_slice(&(nb.len() as u16).to_le_bytes());
    cd.extend_from_slice(&0u16.to_le_bytes());
    cd.extend_from_slice(&0u16.to_le_bytes());
    cd.extend_from_slice(&0u16.to_le_bytes());
    cd.extend_from_slice(&0u16.to_le_bytes());
    cd.extend_from_slice(&(0o100_644u32 << 16).to_le_bytes());
    cd.extend_from_slice(&0u32.to_le_bytes());
    cd.extend_from_slice(nb);
    let cd_size = cd.len() as u32;
    out.extend_from_slice(&cd);

    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}
