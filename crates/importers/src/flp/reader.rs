//! Bounded binary reader for FLP `FLhd` + `FLdt` chunks and TLV event streams.

use encoding_rs::WINDOWS_1252;
use oxitone_core::{codes, OxitoneError};

use super::event_ids::{EV_FL25_META, EV_VERSION, FLDT_MAGIC, FLHD_MAGIC};

pub const MAX_FLP_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_FLP_EVENTS: usize = 2_000_000;

/// Parsed `FLhd` chunk metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlpHeader {
    pub format: i16,
    pub channel_count: u16,
    pub ppq: u16,
}

/// Decoded payload of a single TLV event in `FLdt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventValue<'a> {
    Byte(u8),
    Word(u16),
    Dword(u32),
    Data(&'a [u8]),
}

/// Single TLV event yielded from `FLdt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlpEvent<'a> {
    pub id: u8,
    pub value: EventValue<'a>,
}

/// Parse `FLhd` and validate the `FLdt` chunk envelope, returning the header and raw `FLdt` slice.
pub fn parse_container(bytes: &[u8]) -> Result<(FlpHeader, &[u8]), OxitoneError> {
    if bytes.len() > MAX_FLP_BYTES {
        return Err(OxitoneError::new(
            codes::BUDGET_EXCEEDED,
            format!("FLP file exceeds {MAX_FLP_BYTES} byte limit"),
        ));
    }
    if bytes.len() < 22 {
        return Err(OxitoneError::new(
            codes::INVALID_PROJECT,
            "FLP file is too small to contain FLhd and FLdt headers",
        ));
    }
    if &bytes[0..4] != FLHD_MAGIC {
        return Err(OxitoneError::new(
            codes::INVALID_PROJECT,
            "missing FLhd header magic",
        ));
    }
    let header_len = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    if header_len != 6 {
        return Err(OxitoneError::new(
            codes::INVALID_PROJECT,
            format!("unsupported FLhd length {header_len}; expected 6"),
        ));
    }
    let format = i16::from_le_bytes([bytes[8], bytes[9]]);
    let channel_count = u16::from_le_bytes([bytes[10], bytes[11]]);
    let raw_ppq = u16::from_le_bytes([bytes[12], bytes[13]]);
    let ppq = raw_ppq & 0x7FFF;
    if ppq == 0 {
        return Err(OxitoneError::new(
            codes::INVALID_PROJECT,
            "FLP header specifies invalid PPQ 0",
        ));
    }

    let dt_offset = 8 + header_len;
    if bytes.len() < dt_offset + 8 || &bytes[dt_offset..dt_offset + 4] != FLDT_MAGIC {
        return Err(OxitoneError::new(
            codes::INVALID_PROJECT,
            "missing FLdt data chunk header",
        ));
    }
    let data_len = u32::from_le_bytes([
        bytes[dt_offset + 4],
        bytes[dt_offset + 5],
        bytes[dt_offset + 6],
        bytes[dt_offset + 7],
    ]) as usize;
    let data_start = dt_offset + 8;
    let data_end = data_start
        .checked_add(data_len)
        .ok_or_else(|| OxitoneError::new(codes::INVALID_PROJECT, "FLdt length overflow"))?;
    if data_end > bytes.len() {
        return Err(OxitoneError::new(
            codes::INVALID_PROJECT,
            format!(
                "truncated FLdt chunk: declared {data_len} bytes, only {} available",
                bytes.len() - data_start
            ),
        ));
    }
    Ok((
        FlpHeader {
            format,
            channel_count,
            ppq,
        },
        &bytes[data_start..data_end],
    ))
}

/// Decode all TLV events from an `FLdt` payload within strict event count and bounds budgets.
pub fn decode_events<'a>(data: &'a [u8]) -> Result<Vec<FlpEvent<'a>>, OxitoneError> {
    let mut events = Vec::new();
    let mut pos = 0usize;
    let mut version_major: Option<u32> = None;
    while pos < data.len() {
        if events.len() >= MAX_FLP_EVENTS {
            return Err(OxitoneError::new(
                codes::BUDGET_EXCEEDED,
                format!("FLP event stream exceeds {MAX_FLP_EVENTS} events"),
            ));
        }
        let id = data[pos];
        pos += 1;

        // FL Studio 25+ changed event 172 (`0xAC`) from a 4-byte DWord to a 1-byte payload.
        if id == EV_FL25_META && version_major.is_some_and(|m| m >= 25) {
            let b = *data.get(pos).ok_or_else(truncated)?;
            pos += 1;
            events.push(FlpEvent {
                id,
                value: EventValue::Byte(b),
            });
            continue;
        }

        let value = match id {
            0..=63 => {
                let b = *data.get(pos).ok_or_else(truncated)?;
                pos += 1;
                EventValue::Byte(b)
            }
            64..=127 => {
                let slice = data.get(pos..pos + 2).ok_or_else(truncated)?;
                pos += 2;
                EventValue::Word(u16::from_le_bytes([slice[0], slice[1]]))
            }
            128..=191 => {
                let slice = data.get(pos..pos + 4).ok_or_else(truncated)?;
                pos += 4;
                EventValue::Dword(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
            }
            192..=255 => {
                let len = read_varint(data, &mut pos)?;
                let end = pos.checked_add(len).ok_or_else(|| {
                    OxitoneError::new(codes::INVALID_PROJECT, "TLV length overflow")
                })?;
                let slice = data.get(pos..end).ok_or_else(truncated)?;
                pos = end;
                if id == EV_VERSION && version_major.is_none() {
                    let ver = decode_ascii_string(slice);
                    version_major = parse_fl_version(&ver).map(|(maj, _)| maj);
                }
                EventValue::Data(slice)
            }
        };
        events.push(FlpEvent { id, value });
    }
    Ok(events)
}

fn read_varint(data: &[u8], pos: &mut usize) -> Result<usize, OxitoneError> {
    let mut value: u64 = 0;
    let mut shift = 0u32;
    for _ in 0..5 {
        let byte = *data.get(*pos).ok_or_else(truncated)?;
        *pos += 1;
        value |= u64::from(byte & 0x7F) << shift;
        if (byte & 0x80) == 0 {
            let len = usize::try_from(value).map_err(|_| {
                OxitoneError::new(
                    codes::BUDGET_EXCEEDED,
                    "TLV payload size exceeds address space",
                )
            })?;
            if len > MAX_FLP_BYTES {
                return Err(OxitoneError::new(
                    codes::BUDGET_EXCEEDED,
                    "TLV payload exceeds FLP file budget",
                ));
            }
            return Ok(len);
        }
        shift += 7;
    }
    Err(OxitoneError::new(
        codes::INVALID_PROJECT,
        "malformed TLV varint (exceeded 5 bytes)",
    ))
}

fn truncated() -> OxitoneError {
    OxitoneError::new(
        codes::INVALID_PROJECT,
        "unexpected EOF inside FLdt TLV stream",
    )
}

/// Decode ASCII/ANSI version string (always single-byte in FLP files).
pub fn decode_ascii_string(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let (decoded, _, _) = WINDOWS_1252.decode(&bytes[..end]);
    decoded.trim().to_string()
}

/// Decode FLP text payload using UTF-16LE for FL Studio >= 11.5 (Unicode) or UTF-8 / Windows-1252
/// for legacy files. Also auto-detects UTF-16LE when an even-length payload ends with `\0\0`.
pub fn decode_flp_text(bytes: &[u8], prefer_utf16: bool) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    let looks_utf16 = prefer_utf16
        && bytes.len() >= 2
        && bytes.len().is_multiple_of(2)
        && (bytes.ends_with(&[0, 0]) || bytes[1] == 0);
    if looks_utf16 {
        let mut units = Vec::with_capacity(bytes.len() / 2);
        for chunk in bytes.chunks_exact(2) {
            let unit = u16::from_le_bytes([chunk[0], chunk[1]]);
            if unit == 0 {
                break;
            }
            units.push(unit);
        }
        return String::from_utf16_lossy(&units).trim().to_string();
    }
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    if let Ok(utf8) = std::str::from_utf8(&bytes[..end]) {
        return utf8.trim().to_string();
    }
    let (decoded, _, _) = WINDOWS_1252.decode(&bytes[..end]);
    decoded.trim().to_string()
}

/// Parse FL Studio version string (`"20.8.4.2576"`, `"25.2.4.4960"`) into `(major, minor)`.
pub fn parse_fl_version(version: &str) -> Option<(u32, u32)> {
    let mut parts = version.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts
        .next()
        .and_then(|p| p.parse::<u32>().ok())
        .unwrap_or(0);
    Some((major, minor))
}

#[cfg(test)]
#[path = "../../tests/unit/flp_reader.rs"]
mod tests;
