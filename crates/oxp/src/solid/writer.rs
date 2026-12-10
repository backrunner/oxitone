//! Atomic solid `OXP1` container writer.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use flate2::write::DeflateEncoder;
use oxitone_core::OxitoneError;

use super::io_err;
use crate::format::{
    check_path_collisions, hex_encode, oxp_err, sha256_bytes, validate_entry_path, Compression,
    PackageEntry, SolidWriteOptions, TocEntry, ENTRY_FLAG_EXECUTABLE, FOOTER_SIZE,
    HEADER_FLAG_ALIGNED_4K, HEADER_SIZE, MAX_ENTRIES, MAX_ENTRY_BYTES, MAX_MANIFEST_BYTES,
    OXP1_FOOTER_MAGIC, OXP1_MAGIC, OXP_FORMAT_MAJOR, OXP_FORMAT_MINOR, PAGE_ALIGNMENT,
};

static TMP_NONCE: AtomicU64 = AtomicU64::new(1);

/// Write a verified, atomic solid `OXP1` archive. Entry `"oxp.json"` must be included.
pub fn write_solid(
    out_path: &Path,
    mut entries: Vec<PackageEntry>,
    options: SolidWriteOptions,
) -> Result<String, OxitoneError> {
    if entries.is_empty() || entries.len() > MAX_ENTRIES {
        return Err(oxp_err("OXP1 entry count out of bounds"));
    }
    for e in &entries {
        validate_entry_path(&e.path)?;
        if e.data.len() > MAX_ENTRY_BYTES {
            return Err(oxp_err(format!(
                "OXP1 entry {:?} exceeds size budget",
                e.path
            )));
        }
    }
    check_path_collisions(entries.iter().map(|e| e.path.as_str()))?;
    let manifest_pos = entries
        .iter()
        .position(|e| e.path == "oxp.json")
        .ok_or_else(|| oxp_err("OXP1 archive requires oxp.json entry"))?;
    let manifest_entry = entries.remove(manifest_pos);
    if manifest_entry.data.is_empty() || manifest_entry.data.len() > MAX_MANIFEST_BYTES {
        return Err(oxp_err("OXP1 oxp.json size out of bounds"));
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    if entries.iter().any(|e| e.path == "oxp.json") {
        return Err(oxp_err("duplicate OXP1 entry \"oxp.json\""));
    }
    for pair in entries.windows(2) {
        if pair[0].path == pair[1].path {
            return Err(oxp_err(format!("duplicate OXP1 entry {:?}", pair[0].path)));
        }
    }
    let mut ordered = Vec::with_capacity(entries.len() + 1);
    ordered.push(manifest_entry);
    ordered.extend(entries);

    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(io_err)?;
        }
    }
    let nonce = TMP_NONCE.fetch_add(1, Ordering::Relaxed);
    let tmp_path = out_path.with_extension(format!("oxp.tmp.{}.{nonce}", std::process::id()));
    let mut out = vec![0u8; HEADER_SIZE];

    let mut toc = Vec::with_capacity(ordered.len());
    let mut header_flags = 0u32;
    if options.align_4k && options.compression == Compression::Store {
        header_flags |= HEADER_FLAG_ALIGNED_4K;
    }

    for (idx, entry) in ordered.iter().enumerate() {
        let raw_sha256 = sha256_bytes(&entry.data);
        let compression = if idx == 0 {
            Compression::Store
        } else {
            options.compression
        };
        if idx > 0 && compression == Compression::Store && options.align_4k {
            let rem = (out.len() as u64) % PAGE_ALIGNMENT;
            if rem != 0 {
                let pad = (PAGE_ALIGNMENT - rem) as usize;
                out.resize(out.len() + pad, 0u8);
            }
        }
        let data_offset = out.len() as u64;
        let stored_bytes = match compression {
            Compression::Store => entry.data.clone(),
            Compression::DeflateRaw => {
                let mut enc = DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                enc.write_all(&entry.data).map_err(io_err)?;
                enc.finish().map_err(io_err)?
            }
        };
        out.extend_from_slice(&stored_bytes);
        toc.push(TocEntry {
            path: entry.path.clone(),
            kind: entry.kind,
            compression,
            flags: if entry.executable {
                ENTRY_FLAG_EXECUTABLE
            } else {
                0
            },
            data_offset,
            stored_size: stored_bytes.len() as u64,
            uncompressed_size: entry.data.len() as u64,
            raw_sha256,
        });
    }

    let toc_offset = out.len() as u64;
    let mut toc_bytes = Vec::new();
    for t in &toc {
        let pb = t.path.as_bytes();
        toc_bytes.extend_from_slice(&(pb.len() as u16).to_le_bytes());
        toc_bytes.push(t.kind as u8);
        toc_bytes.push(t.compression as u8);
        toc_bytes.extend_from_slice(&t.flags.to_le_bytes());
        toc_bytes.extend_from_slice(&t.data_offset.to_le_bytes());
        toc_bytes.extend_from_slice(&t.stored_size.to_le_bytes());
        toc_bytes.extend_from_slice(&t.uncompressed_size.to_le_bytes());
        toc_bytes.extend_from_slice(&t.raw_sha256);
        toc_bytes.extend_from_slice(pb);
    }
    if toc_bytes.len() > MAX_MANIFEST_BYTES {
        return Err(oxp_err("OXP1 TOC exceeds maximum size"));
    }
    let toc_crc32 = crc32fast::hash(&toc_bytes);
    out.extend_from_slice(&toc_bytes);

    let total_file_size = (out.len() + FOOTER_SIZE) as u64;
    let mut hbuf = [0u8; HEADER_SIZE];
    hbuf[0..8].copy_from_slice(&OXP1_MAGIC);
    hbuf[8..10].copy_from_slice(&OXP_FORMAT_MAJOR.to_le_bytes());
    hbuf[10..12].copy_from_slice(&OXP_FORMAT_MINOR.to_le_bytes());
    hbuf[12..16].copy_from_slice(&header_flags.to_le_bytes());
    hbuf[16..24].copy_from_slice(&toc[0].data_offset.to_le_bytes());
    hbuf[24..32].copy_from_slice(&toc[0].stored_size.to_le_bytes());
    hbuf[32..40].copy_from_slice(&toc_offset.to_le_bytes());
    hbuf[40..44].copy_from_slice(&(toc.len() as u32).to_le_bytes());
    hbuf[48..56].copy_from_slice(&total_file_size.to_le_bytes());
    let header_crc32 = crc32fast::hash(&hbuf[0..56]);
    hbuf[56..60].copy_from_slice(&header_crc32.to_le_bytes());
    out[0..HEADER_SIZE].copy_from_slice(&hbuf);

    let archive_sha256 = sha256_bytes(&out);
    out.extend_from_slice(&archive_sha256);
    out.extend_from_slice(&toc_crc32.to_le_bytes());
    out.extend_from_slice(&OXP1_FOOTER_MAGIC);

    let write_res = (|| -> std::io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(&out)?;
        file.sync_all()?;
        drop(file);
        #[cfg(windows)]
        if out_path.exists() {
            let _ = fs::remove_file(out_path);
        }
        fs::rename(&tmp_path, out_path)?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(io_err(err));
    }
    Ok(hex_encode(&archive_sha256))
}
