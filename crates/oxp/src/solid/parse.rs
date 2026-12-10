//! Binary header, TOC, and footer parsing for `OXP1` solid archives.

use oxitone_core::{codes, OxitoneError};

use crate::format::{
    oxp_err, validate_entry_path, Compression, OxpFooter, OxpHeader, SectionKind, TocEntry,
    FOOTER_SIZE, HEADER_FLAG_ALIGNED_4K, HEADER_SIZE, MAX_ENTRIES, MAX_ENTRY_BYTES,
    MAX_MANIFEST_BYTES, MAX_PATH_BYTES, OXP1_FOOTER_MAGIC, OXP1_MAGIC, OXP_FORMAT_MAJOR,
    PAGE_ALIGNMENT, TOC_ENTRY_FIXED_SIZE,
};

fn u16_le(b: &[u8]) -> u16 {
    u16::from_le_bytes(b.try_into().unwrap())
}

fn u32_le(b: &[u8]) -> u32 {
    u32::from_le_bytes(b.try_into().unwrap())
}

fn u64_le(b: &[u8]) -> u64 {
    u64::from_le_bytes(b.try_into().unwrap())
}

pub(super) fn parse_header(
    buf: &[u8; HEADER_SIZE],
    actual_len: u64,
) -> Result<OxpHeader, OxitoneError> {
    if buf[0..8] != OXP1_MAGIC {
        return Err(oxp_err("file is not an OXP1 archive (bad magic)"));
    }
    let format_major = u16_le(&buf[8..10]);
    let format_minor = u16_le(&buf[10..12]);
    if format_major != OXP_FORMAT_MAJOR {
        return Err(OxitoneError::new(
            codes::PLUGIN_ABI_MISMATCH,
            format!("unsupported OXP1 container version {format_major}.{format_minor}"),
        ));
    }
    let header_flags = u32_le(&buf[12..16]);
    let manifest_offset = u64_le(&buf[16..24]);
    let manifest_len = u64_le(&buf[24..32]);
    let toc_offset = u64_le(&buf[32..40]);
    let toc_entry_count = u32_le(&buf[40..44]);
    let reserved1 = u32_le(&buf[44..48]);
    let total_file_size = u64_le(&buf[48..56]);
    let header_crc32 = u32_le(&buf[56..60]);
    let reserved2 = u32_le(&buf[60..64]);
    if reserved1 != 0 || reserved2 != 0 {
        return Err(oxp_err("OXP1 header reserved bytes must be zero"));
    }
    if crc32fast::hash(&buf[0..56]) != header_crc32 {
        return Err(oxp_err("OXP1 header CRC32 mismatch"));
    }
    if total_file_size != actual_len || actual_len < (HEADER_SIZE + FOOTER_SIZE) as u64 {
        return Err(oxp_err("OXP1 total_file_size does not match file length"));
    }
    if toc_entry_count == 0 || toc_entry_count as usize > MAX_ENTRIES {
        return Err(oxp_err("OXP1 TOC entry count out of bounds"));
    }
    let footer_offset = total_file_size - FOOTER_SIZE as u64;
    if manifest_offset < HEADER_SIZE as u64
        || manifest_len == 0
        || manifest_len > MAX_MANIFEST_BYTES as u64
        || manifest_offset.saturating_add(manifest_len) > toc_offset
        || toc_offset > footer_offset
    {
        return Err(oxp_err("OXP1 manifest or TOC bounds are invalid"));
    }
    Ok(OxpHeader {
        format_major,
        format_minor,
        header_flags,
        manifest_offset,
        manifest_len,
        toc_offset,
        toc_entry_count,
        total_file_size,
        header_crc32,
    })
}

pub(super) fn parse_footer(buf: &[u8; FOOTER_SIZE]) -> Result<OxpFooter, OxitoneError> {
    if buf[36..44] != OXP1_FOOTER_MAGIC {
        return Err(oxp_err("OXP1 footer magic mismatch (truncated or corrupt)"));
    }
    let mut archive_sha256 = [0u8; 32];
    archive_sha256.copy_from_slice(&buf[0..32]);
    Ok(OxpFooter {
        archive_sha256,
        toc_crc32: u32_le(&buf[32..36]),
    })
}

pub(super) fn parse_toc(
    toc_bytes: &[u8],
    header: &OxpHeader,
) -> Result<Vec<TocEntry>, OxitoneError> {
    let mut entries: Vec<TocEntry> = Vec::with_capacity(header.toc_entry_count as usize);
    let mut pos = 0usize;
    let mut prev_end = HEADER_SIZE as u64;
    for i in 0..header.toc_entry_count as usize {
        if pos + TOC_ENTRY_FIXED_SIZE > toc_bytes.len() {
            return Err(oxp_err("OXP1 TOC truncated"));
        }
        let head = &toc_bytes[pos..pos + TOC_ENTRY_FIXED_SIZE];
        let path_len = u16_le(&head[0..2]) as usize;
        if path_len == 0 || path_len > MAX_PATH_BYTES {
            return Err(oxp_err("OXP1 TOC path length out of bounds"));
        }
        let kind = SectionKind::from_u8(head[2])?;
        let compression = Compression::from_u8(head[3])?;
        let flags = u32_le(&head[4..8]);
        let data_offset = u64_le(&head[8..16]);
        let stored_size = u64_le(&head[16..24]);
        let uncompressed_size = u64_le(&head[24..32]);
        let mut raw_sha256 = [0u8; 32];
        raw_sha256.copy_from_slice(&head[32..64]);
        pos += TOC_ENTRY_FIXED_SIZE;
        if pos + path_len > toc_bytes.len() {
            return Err(oxp_err("OXP1 TOC path truncated"));
        }
        let path = std::str::from_utf8(&toc_bytes[pos..pos + path_len])
            .map_err(|_| oxp_err("OXP1 TOC path is not UTF-8"))?
            .to_owned();
        pos += path_len;
        validate_entry_path(&path)?;
        if uncompressed_size > MAX_ENTRY_BYTES as u64 || stored_size > MAX_ENTRY_BYTES as u64 {
            return Err(oxp_err("OXP1 entry exceeds size budget"));
        }
        if compression == Compression::Store && stored_size != uncompressed_size {
            return Err(oxp_err("OXP1 Store entry size mismatch"));
        }
        let end = data_offset
            .checked_add(stored_size)
            .ok_or_else(|| oxp_err("OXP1 data_offset overflow"))?;
        if data_offset < prev_end || end > header.toc_offset {
            return Err(oxp_err("OXP1 entry payload overlaps or escapes TOC"));
        }
        prev_end = end;
        if i == 0 {
            if path != "oxp.json"
                || kind != SectionKind::Manifest
                || compression != Compression::Store
            {
                return Err(oxp_err(
                    "OXP1 entry 0 must be uncompressed Manifest oxp.json",
                ));
            }
        } else {
            if path == "oxp.json" {
                return Err(oxp_err("duplicate oxp.json entry in OXP1 TOC"));
            }
            if header.header_flags & HEADER_FLAG_ALIGNED_4K != 0
                && compression == Compression::Store
                && data_offset % PAGE_ALIGNMENT != 0
            {
                return Err(oxp_err(
                    "OXP1 aligned Store entry is not 4 KiB page-aligned",
                ));
            }
            if i > 1 && entries[i - 1].path >= path {
                return Err(oxp_err("OXP1 TOC entries must be unique and sorted"));
            }
        }
        entries.push(TocEntry {
            path,
            kind,
            compression,
            flags,
            data_offset,
            stored_size,
            uncompressed_size,
            raw_sha256,
        });
    }
    if pos != toc_bytes.len() {
        return Err(oxp_err("OXP1 TOC contains trailing bytes"));
    }
    Ok(entries)
}
