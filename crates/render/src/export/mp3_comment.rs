//! Exact CBR duration for Core Audio. With only an Info header, Core Audio
//! can estimate an extra packet. Keep Info and duplicate its trim values in
//! the iTunSMPB comment, which includes the exact original sample count.

use std::path::Path;

use oxitone_core::OxitoneError;

use super::atomic::io_err;

// ID3v2.3 header, COMM header, then an ISO-8859-1 comment with 12 fixed-width
// hexadecimal fields. Reserve the same space at open and fill it after flush.
pub(super) const ID3_SIZE: usize = 10 + 10 + 130;

pub(super) fn cbr_comment(
    frame: &[u8],
    samples: u64,
    path: &Path,
) -> Result<[u8; ID3_SIZE], OxitoneError> {
    let invalid = || io_err(path, "invalid MP3 Info tag for stereo gapless export");
    let header = frame.first_chunk::<4>().ok_or_else(invalid)?;
    let (offset, packet) = match header[1] {
        0xfb => (36, 1152u64),    // MPEG-1 stereo, no CRC
        0xf3 | 0xe3 => (21, 576), // MPEG-2 or MPEG-2.5
        _ => return Err(invalid()),
    };
    let tag = frame.get(offset..offset + 156).ok_or_else(invalid)?;
    // Stereo LAME tags carry frame and byte counts, a seek table and quality.
    if &tag[..8] != b"Info\0\0\0\x0f" || &tag[120..124] != b"LAME" {
        return Err(invalid());
    }
    let packets = u32::from_be_bytes(tag[8..12].try_into().unwrap());
    let trim = u32::from_be_bytes([0, tag[141], tag[142], tag[143]]);
    let delay = trim >> 12;
    let padding = trim & 0xfff;
    let valid = (u64::from(packets) * packet).checked_sub(u64::from(delay + padding));
    if valid != Some(samples) {
        return Err(io_err(
            path,
            "MP3 Info duration differs from the encoder input",
        ));
    }

    let text = format!(
        "\0engiTunSMPB\0 00000000 {delay:08X} {padding:08X} {samples:016X} \
         00000000 00000000 00000000 00000000 00000000 00000000 00000000 00000000\0"
    );
    let mut id3 = [0; ID3_SIZE];
    id3[..4].copy_from_slice(b"ID3\x03");
    // The tag size is synchsafe. The v2.3 frame size is a plain big-endian integer.
    id3[8] = ((ID3_SIZE - 10) >> 7) as u8;
    id3[9] = ((ID3_SIZE - 10) & 0x7f) as u8;
    id3[10..14].copy_from_slice(b"COMM");
    id3[14..18].copy_from_slice(&(text.len() as u32).to_be_bytes());
    id3[20..].copy_from_slice(text.as_bytes());
    Ok(id3)
}

#[cfg(test)]
#[path = "../../tests/unit/export/mp3_comment.rs"]
mod tests;
