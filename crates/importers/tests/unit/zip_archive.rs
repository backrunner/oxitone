use super::*;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use std::io::Write;

fn build_zip(entries: &[(&str, &[u8], u16, u16)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for &(name, data, method, unix_mode) in entries {
        let local_offset = out.len() as u32;
        let mut crc = Crc32::new();
        crc.update(data);
        let crc_val = crc.finalize();
        let compressed = match method {
            0 => data.to_vec(),
            8 => {
                let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
                enc.write_all(data).unwrap();
                enc.finish().unwrap()
            }
            _ => unreachable!(),
        };
        let name_bytes = name.as_bytes();
        out.extend_from_slice(&LOCAL_FILE_SIG.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&crc_val.to_le_bytes());
        out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(&compressed);

        central.extend_from_slice(&CENTRAL_DIR_SIG.to_le_bytes());
        let made_by = (3u16 << 8) | 20u16;
        central.extend_from_slice(&made_by.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&crc_val.to_le_bytes());
        central.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        let ext_attrs = u32::from(unix_mode) << 16;
        central.extend_from_slice(&ext_attrs.to_le_bytes());
        central.extend_from_slice(&local_offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&EOCD_SIG.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

#[test]
fn reads_stored_and_deflated_entries() {
    let raw = build_zip(&[
        ("song.flp", b"FLhd\x06\x00\x00\x00", 0, 0o100_644),
        ("samples/kick.wav", b"RIFF0000WAVEfmt ", 8, 0o100_644),
    ]);
    let archive = ZipArchive::from_bytes(raw).expect("valid zip");
    assert_eq!(
        archive.read_entry("song.flp").unwrap(),
        b"FLhd\x06\x00\x00\x00"
    );
    assert_eq!(
        archive.read_entry("samples/kick.wav").unwrap(),
        b"RIFF0000WAVEfmt "
    );
}

#[test]
fn rejects_zip_slip_and_symlinks() {
    let slip = build_zip(&[("../escape.wav", b"bad", 0, 0o100_644)]);
    let err = ZipArchive::from_bytes(slip).unwrap_err();
    assert_eq!(err.code, codes::INVALID_PROJECT);

    let sym = build_zip(&[("link.wav", b"/etc/passwd", 0, 0o120_777)]);
    let err = ZipArchive::from_bytes(sym).unwrap_err();
    assert_eq!(err.code, codes::INVALID_PROJECT);
}

#[test]
fn rejects_corrupted_crc32() {
    let mut raw = build_zip(&[("data.bin", b"hello oxitone", 0, 0o100_644)]);
    // Flip a byte inside the stored payload to break CRC32.
    let pos = raw.windows(5).position(|w| w == b"hello").unwrap();
    raw[pos] ^= 0xFF;
    let archive = ZipArchive::from_bytes(raw).unwrap();
    let err = archive.read_entry("data.bin").unwrap_err();
    assert_eq!(err.code, codes::INVALID_PROJECT);
}
