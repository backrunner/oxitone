//! OXP1 custom binary container constants, header/TOC/footer definitions,
//! path validation, and hashing helpers.

use std::fmt::Write as _;

use oxitone_core::{codes, OxitoneError};
use sha2::{Digest, Sha256};

pub use crate::manifest::validate_manifest;

pub const OXP1_MAGIC: [u8; 8] = *b"OXP1\x00\x0D\x0A\x1A";
pub const OXP1_FOOTER_MAGIC: [u8; 8] = *b"1PXO\x00\x0D\x0A\x1A";
pub const OXP_FORMAT_MAJOR: u16 = 1;
pub const OXP_FORMAT_MINOR: u16 = 0;

pub const HEADER_SIZE: usize = 64;
pub const FOOTER_SIZE: usize = 44;
pub const TOC_ENTRY_FIXED_SIZE: usize = 64; // 2 + 1 + 1 + 4 + 8 + 8 + 8 + 32

pub const HEADER_FLAG_ALIGNED_4K: u32 = 1 << 0;
pub const ENTRY_FLAG_EXECUTABLE: u32 = 1 << 0;

pub const MAX_ENTRIES: usize = 4096;
pub const MAX_PATH_BYTES: usize = 512;
pub const MAX_MANIFEST_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_ENTRY_BYTES: usize = 512 * 1024 * 1024;
pub const PAGE_ALIGNMENT: u64 = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum SectionKind {
    Manifest = 0,
    Binary = 1,
    Ui = 2,
    Preset = 3,
    Resource = 4,
    Types = 5,
    Signature = 6,
    Other = 7,
}

impl SectionKind {
    pub fn from_u8(v: u8) -> Result<Self, OxitoneError> {
        match v {
            0 => Ok(Self::Manifest),
            1 => Ok(Self::Binary),
            2 => Ok(Self::Ui),
            3 => Ok(Self::Preset),
            4 => Ok(Self::Resource),
            5 => Ok(Self::Types),
            6 => Ok(Self::Signature),
            7 => Ok(Self::Other),
            _ => Err(oxp_err(format!("unknown OXP1 section kind: {v}"))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Compression {
    Store = 0,
    DeflateRaw = 1,
}

impl Compression {
    pub fn from_u8(v: u8) -> Result<Self, OxitoneError> {
        match v {
            0 => Ok(Self::Store),
            1 => Ok(Self::DeflateRaw),
            _ => Err(oxp_err(format!("unsupported OXP1 compression codec: {v}"))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OxpHeader {
    pub format_major: u16,
    pub format_minor: u16,
    pub header_flags: u32,
    pub manifest_offset: u64,
    pub manifest_len: u64,
    pub toc_offset: u64,
    pub toc_entry_count: u32,
    pub total_file_size: u64,
    pub header_crc32: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TocEntry {
    pub path: String,
    pub kind: SectionKind,
    pub compression: Compression,
    pub flags: u32,
    pub data_offset: u64,
    pub stored_size: u64,
    pub uncompressed_size: u64,
    pub raw_sha256: [u8; 32],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OxpFooter {
    pub archive_sha256: [u8; 32],
    pub toc_crc32: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SolidWriteOptions {
    pub compression: Compression,
    pub align_4k: bool,
}

impl Default for SolidWriteOptions {
    fn default() -> Self {
        Self {
            compression: Compression::DeflateRaw,
            align_4k: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PackageEntry {
    pub path: String,
    pub kind: SectionKind,
    pub executable: bool,
    pub data: Vec<u8>,
}

pub fn oxp_err(message: impl Into<String>) -> OxitoneError {
    OxitoneError::new(codes::PLUGIN_MANIFEST_MISMATCH, message)
}

pub fn validate_entry_path(path: &str) -> Result<(), OxitoneError> {
    if path.is_empty() || path.len() > MAX_PATH_BYTES {
        return Err(oxp_err("OXP entry path length out of bounds"));
    }
    if path.starts_with('/')
        || path.ends_with('/')
        || path.contains('\\')
        || path.contains('\0')
        || path.contains(':')
    {
        return Err(oxp_err(format!("invalid OXP entry path: {path:?}")));
    }
    if path.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err(oxp_err(format!("control byte in OXP entry path: {path:?}")));
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(oxp_err(format!("unsafe segment in OXP path: {path:?}")));
        }
    }
    Ok(())
}

pub fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize().into()
}

pub fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

pub fn sha256_hex(data: &[u8]) -> String {
    hex_encode(&sha256_bytes(data))
}

pub fn is_valid_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn is_valid_plugin_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && !s.contains("..")
        && s.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

pub fn check_path_collisions<'a>(
    paths: impl IntoIterator<Item = &'a str>,
) -> Result<(), OxitoneError> {
    let mut lower_seen = std::collections::HashSet::new();
    let mut all = Vec::new();
    for p in paths {
        let lower = p.to_ascii_lowercase();
        if !lower_seen.insert(lower) {
            return Err(oxp_err(format!(
                "duplicate or case-colliding OXP entry {p:?}"
            )));
        }
        all.push(p);
    }
    all.sort_unstable();
    for pair in all.windows(2) {
        if pair[1].starts_with(pair[0]) && pair[1].as_bytes().get(pair[0].len()) == Some(&b'/') {
            return Err(oxp_err(format!(
                "OXP entry path collision between {:?} and {:?}",
                pair[0], pair[1]
            )));
        }
    }
    Ok(())
}
