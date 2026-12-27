//! Resolve the end trim of one Ogg Vorbis logical stream. Symphonia may
//! miss the last packet's trim when the audio fits in a single page.

/// Walk Ogg pages by lacing lengths. Looking for the last OggS byte pattern
/// can select a different stream or bytes inside a compressed packet.
pub(super) fn final_granule(mut bytes: &[u8], serial: u32) -> Option<u64> {
    let mut last = None;
    while !bytes.is_empty() {
        let (header, rest) = bytes.split_at_checked(27)?;
        if &header[..5] != b"OggS\0" {
            return None;
        }
        let (segments, data) = rest.split_at_checked(usize::from(header[26]))?;
        let length: usize = segments.iter().map(|&n| usize::from(n)).sum();
        bytes = data.get(length..)?;
        if u32::from_le_bytes(header[14..18].try_into().ok()?) != serial {
            continue;
        }
        let pos = u64::from_le_bytes(header[6..14].try_into().ok()?);
        if pos != u64::MAX {
            last = Some(pos);
        }
        if header[5] & 4 != 0 {
            return last;
        }
    }
    None
}

#[cfg(test)]
#[path = "../../tests/unit/decode/ogg.rs"]
mod tests;
