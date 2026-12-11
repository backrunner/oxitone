//! Low-level ZIP binary validation helpers (EOCD scan, anti-zip-slip path check, little-endian reads).

use oxitone_core::{codes, OxitoneError};

pub const EOCD_SIG: u32 = 0x0605_4b50;
const MAX_EOCD_SCAN: usize = 65_535 + 22;

pub fn find_eocd(bytes: &[u8]) -> Result<usize, OxitoneError> {
    if bytes.len() < 22 {
        return Err(OxitoneError::new(
            codes::INVALID_PROJECT,
            "ZIP archive too small",
        ));
    }
    let min_pos = bytes.len().saturating_sub(MAX_EOCD_SCAN);
    for pos in (min_pos..=bytes.len() - 22).rev() {
        if read_u32(bytes, pos)? == EOCD_SIG {
            let comment_len = read_u16(bytes, pos + 20)? as usize;
            if pos + 22 + comment_len == bytes.len() {
                return Ok(pos);
            }
        }
    }
    Err(OxitoneError::new(
        codes::INVALID_PROJECT,
        "ZIP end-of-central-directory record not found",
    ))
}

pub fn validate_zip_path(raw: &str) -> Result<String, OxitoneError> {
    if raw.is_empty() || raw.contains('\0') {
        return Err(OxitoneError::new(
            codes::INVALID_PROJECT,
            "ZIP entry has empty or NUL path",
        ));
    }
    let normalized = raw.replace('\\', "/");
    if normalized.starts_with('/') || normalized.contains(':') {
        return Err(OxitoneError::with_path(
            codes::INVALID_PROJECT,
            "ZIP entry must use a relative path",
            raw,
        ));
    }
    for segment in normalized.split('/') {
        if segment == ".." {
            return Err(OxitoneError::with_path(
                codes::INVALID_PROJECT,
                "ZIP entry escapes archive root",
                raw,
            ));
        }
    }
    Ok(normalized)
}

pub fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, OxitoneError> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| OxitoneError::new(codes::INVALID_PROJECT, "unexpected EOF in ZIP"))?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

pub fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, OxitoneError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| OxitoneError::new(codes::INVALID_PROJECT, "unexpected EOF in ZIP"))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}
