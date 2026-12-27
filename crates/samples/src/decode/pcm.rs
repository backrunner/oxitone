//! Left-aligned PCM in one to four bytes. WAV 8-bit is offset binary,
//! all other integer encodings here are two's complement.
pub(super) fn integer(bytes: &[u8], valid: u16, little_endian: bool, unsigned: bool) -> f32 {
    let mut word = [0u8; 4];
    if little_endian {
        for (dst, &src) in word.iter_mut().zip(bytes.iter().rev()) {
            *dst = src;
        }
    } else {
        word[..bytes.len()].copy_from_slice(bytes);
    }
    if unsigned {
        word[0] ^= 0x80;
    }
    // Remove low padding bits before the one conversion to engine precision.
    let sample = i32::from_be_bytes(word) & (i32::MIN >> (valid - 1));
    sample as f32 * (1.0 / 2_147_483_648.0)
}
