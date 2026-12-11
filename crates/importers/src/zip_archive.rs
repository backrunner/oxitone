//! Safe, bounded pure-Rust ZIP archive reader (Stored + Deflate) for FL zipped loop packages
//! and future ZIP-based DAW project containers (e.g. `.dawproject`).

use std::collections::BTreeMap;
use std::io::Read;

use crc32fast::Hasher as Crc32;
use flate2::read::DeflateDecoder;
use oxitone_core::{codes, OxitoneError};

#[cfg(test)]
use crate::zip_validate::EOCD_SIG;
use crate::zip_validate::{find_eocd, read_u16, read_u32, validate_zip_path};

const LOCAL_FILE_SIG: u32 = 0x0403_4b50;
const CENTRAL_DIR_SIG: u32 = 0x0201_4b50;
const MAX_ENTRIES: usize = 4_096;
const MAX_ENTRY_BYTES: usize = 64 * 1024 * 1024;
const MAX_TOTAL_UNCOMPRESSED: usize = 256 * 1024 * 1024;
const UNIX_SYMLINK_MODE: u16 = 0o120_000;
const UNIX_MODE_MASK: u16 = 0o170_000;

/// Single validated file entry from a ZIP archive.
#[derive(Debug, Clone)]
pub struct ZipEntry {
    pub name: String,
    pub compression: u16,
    pub crc32: u32,
    pub compressed_size: usize,
    pub uncompressed_size: usize,
    local_header_offset: usize,
}

/// Read-only in-memory view over a validated ZIP archive.
#[derive(Debug, Clone)]
pub struct ZipArchive {
    bytes: Vec<u8>,
    entries: BTreeMap<String, ZipEntry>,
}

impl ZipArchive {
    pub fn is_zip_magic(header: &[u8]) -> bool {
        header.len() >= 4 && header[..4] == [b'P', b'K', 0x03, 0x04]
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, OxitoneError> {
        let eocd_offset = find_eocd(&bytes)?;
        let entry_count = read_u16(&bytes, eocd_offset + 10)? as usize;
        let cd_size = read_u32(&bytes, eocd_offset + 12)? as usize;
        let cd_offset = read_u32(&bytes, eocd_offset + 16)? as usize;
        if entry_count > MAX_ENTRIES {
            return Err(OxitoneError::new(
                codes::BUDGET_EXCEEDED,
                format!("ZIP archive exceeds maximum entry limit ({MAX_ENTRIES})"),
            ));
        }
        let cd_end = cd_offset.checked_add(cd_size).ok_or_else(|| {
            OxitoneError::new(codes::INVALID_PROJECT, "ZIP central directory overflow")
        })?;
        if cd_end > eocd_offset {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                "ZIP central directory extends past end of central directory",
            ));
        }

        let mut entries = BTreeMap::new();
        let mut cursor = cd_offset;
        let mut total_uncompressed = 0usize;
        for _ in 0..entry_count {
            if cursor + 46 > cd_end {
                return Err(OxitoneError::new(
                    codes::INVALID_PROJECT,
                    "truncated ZIP central directory entry",
                ));
            }
            if read_u32(&bytes, cursor)? != CENTRAL_DIR_SIG {
                return Err(OxitoneError::new(
                    codes::INVALID_PROJECT,
                    "invalid ZIP central directory signature",
                ));
            }
            let version_made_by = read_u16(&bytes, cursor + 4)?;
            let compression = read_u16(&bytes, cursor + 10)?;
            let crc32 = read_u32(&bytes, cursor + 16)?;
            let compressed_size = read_u32(&bytes, cursor + 20)? as usize;
            let uncompressed_size = read_u32(&bytes, cursor + 24)? as usize;
            let name_len = read_u16(&bytes, cursor + 28)? as usize;
            let extra_len = read_u16(&bytes, cursor + 30)? as usize;
            let comment_len = read_u16(&bytes, cursor + 32)? as usize;
            let ext_attrs = read_u32(&bytes, cursor + 38)?;
            let local_offset = read_u32(&bytes, cursor + 42)? as usize;

            let name_start = cursor + 46;
            let name_end = name_start + name_len;
            let next_cursor = name_end + extra_len + comment_len;
            if next_cursor > cd_end {
                return Err(OxitoneError::new(
                    codes::INVALID_PROJECT,
                    "ZIP central directory entry exceeds directory bounds",
                ));
            }
            if (version_made_by >> 8) == 3
                && (((ext_attrs >> 16) as u16) & UNIX_MODE_MASK) == UNIX_SYMLINK_MODE
            {
                return Err(OxitoneError::new(
                    codes::INVALID_PROJECT,
                    "ZIP archive must not contain symbolic links",
                ));
            }
            let raw_name = std::str::from_utf8(&bytes[name_start..name_end]).map_err(|_| {
                OxitoneError::new(codes::INVALID_PROJECT, "ZIP entry name is not valid UTF-8")
            })?;
            let normalized = validate_zip_path(raw_name)?;
            cursor = next_cursor;
            if normalized.ends_with('/') {
                continue;
            }
            if uncompressed_size > MAX_ENTRY_BYTES {
                return Err(OxitoneError::new(
                    codes::BUDGET_EXCEEDED,
                    format!("ZIP entry {normalized:?} exceeds {MAX_ENTRY_BYTES} byte limit"),
                ));
            }
            total_uncompressed = total_uncompressed
                .checked_add(uncompressed_size)
                .ok_or_else(|| {
                    OxitoneError::new(
                        codes::BUDGET_EXCEEDED,
                        "ZIP total uncompressed size overflow",
                    )
                })?;
            if total_uncompressed > MAX_TOTAL_UNCOMPRESSED {
                return Err(OxitoneError::new(
                    codes::BUDGET_EXCEEDED,
                    format!(
                        "ZIP total uncompressed size exceeds {MAX_TOTAL_UNCOMPRESSED} byte limit"
                    ),
                ));
            }
            entries.insert(
                normalized.clone(),
                ZipEntry {
                    name: normalized,
                    compression,
                    crc32,
                    compressed_size,
                    uncompressed_size,
                    local_header_offset: local_offset,
                },
            );
        }
        Ok(Self { bytes, entries })
    }

    pub fn entry_names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    pub fn read_entry(&self, name: &str) -> Result<Vec<u8>, OxitoneError> {
        let entry = self.entries.get(name).ok_or_else(|| {
            OxitoneError::with_path(codes::ASSET_UNAVAILABLE, "missing ZIP entry", name)
        })?;
        let off = entry.local_header_offset;
        if off + 30 > self.bytes.len() || read_u32(&self.bytes, off)? != LOCAL_FILE_SIG {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                format!("corrupt local header for ZIP entry {:?}", entry.name),
            ));
        }
        let name_len = read_u16(&self.bytes, off + 26)? as usize;
        let extra_len = read_u16(&self.bytes, off + 28)? as usize;
        let data_start = off + 30 + name_len + extra_len;
        let data_end = data_start
            .checked_add(entry.compressed_size)
            .ok_or_else(|| {
                OxitoneError::new(codes::INVALID_PROJECT, "ZIP entry bounds overflow")
            })?;
        if data_end > self.bytes.len() {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                format!("truncated payload for ZIP entry {:?}", entry.name),
            ));
        }
        let raw = &self.bytes[data_start..data_end];
        let out = match entry.compression {
            0 => raw.to_vec(),
            8 => inflate_bounded(raw, entry.uncompressed_size, &entry.name)?,
            method => {
                return Err(OxitoneError::new(
                    codes::INVALID_PROJECT,
                    format!(
                        "unsupported ZIP compression method {method} in {:?}",
                        entry.name
                    ),
                ));
            }
        };
        if out.len() != entry.uncompressed_size {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                format!("ZIP entry {:?} decompressed length mismatch", entry.name),
            ));
        }
        let mut crc = Crc32::new();
        crc.update(&out);
        if crc.finalize() != entry.crc32 {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                format!("ZIP entry {:?} CRC32 checksum mismatch", entry.name),
            ));
        }
        Ok(out)
    }
}

fn inflate_bounded(raw: &[u8], expected: usize, name: &str) -> Result<Vec<u8>, OxitoneError> {
    let limit = expected.min(MAX_ENTRY_BYTES) as u64 + 1;
    let mut decoder = DeflateDecoder::new(raw).take(limit);
    let mut out = Vec::with_capacity(expected.min(1024 * 1024));
    decoder.read_to_end(&mut out).map_err(|err| {
        OxitoneError::with_path(
            codes::INVALID_PROJECT,
            format!("failed to inflate ZIP entry: {err}"),
            name,
        )
    })?;
    if out.len() > expected || out.len() > MAX_ENTRY_BYTES {
        return Err(OxitoneError::with_path(
            codes::BUDGET_EXCEEDED,
            "ZIP entry expanded beyond declared size limit",
            name,
        ));
    }
    Ok(out)
}

#[cfg(test)]
#[path = "../tests/unit/zip_archive.rs"]
mod tests;
