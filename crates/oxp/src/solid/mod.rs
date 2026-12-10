//! Custom binary `OXP1` solid container reader and verifier.

mod parse;
mod writer;

pub use writer::write_solid;

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use flate2::read::DeflateDecoder;
use oxitone_core::wire::OxpManifest;
use oxitone_core::{codes, OxitoneError};
use sha2::{Digest, Sha256};

use crate::format::{
    hex_encode, oxp_err, sha256_bytes, validate_manifest, Compression, OxpFooter, OxpHeader,
    TocEntry, FOOTER_SIZE, HEADER_SIZE, MAX_MANIFEST_BYTES,
};
use parse::{parse_footer, parse_header, parse_toc};

#[derive(Debug, Clone)]
pub struct SolidArchive {
    path: PathBuf,
    header: OxpHeader,
    footer: OxpFooter,
    entries: Vec<TocEntry>,
    manifest: OxpManifest,
}

pub(super) fn io_err(e: std::io::Error) -> OxitoneError {
    OxitoneError::new(codes::ASSET_UNAVAILABLE, e.to_string())
}

impl SolidArchive {
    /// Fast O(1) manifest read without parsing TOC or reading binary payloads.
    pub fn read_manifest_fast(path: &Path) -> Result<OxpManifest, OxitoneError> {
        let mut file = File::open(path).map_err(io_err)?;
        let len = file.metadata().map_err(io_err)?.len();
        let mut hbuf = [0u8; HEADER_SIZE];
        file.read_exact(&mut hbuf).map_err(io_err)?;
        let header = parse_header(&hbuf, len)?;
        file.seek(SeekFrom::Start(header.manifest_offset))
            .map_err(io_err)?;
        let mut mbuf = vec![0u8; header.manifest_len as usize];
        file.read_exact(&mut mbuf).map_err(io_err)?;
        let manifest: OxpManifest = serde_json::from_slice(&mbuf)
            .map_err(|e| oxp_err(format!("invalid oxp.json manifest: {e}")))?;
        validate_manifest(&manifest)?;
        Ok(manifest)
    }

    pub fn open(path: &Path) -> Result<Self, OxitoneError> {
        let mut file = File::open(path).map_err(io_err)?;
        let len = file.metadata().map_err(io_err)?.len();
        let mut hbuf = [0u8; HEADER_SIZE];
        file.read_exact(&mut hbuf).map_err(io_err)?;
        let header = parse_header(&hbuf, len)?;
        let footer_offset = len - FOOTER_SIZE as u64;
        file.seek(SeekFrom::Start(footer_offset)).map_err(io_err)?;
        let mut fbuf = [0u8; FOOTER_SIZE];
        file.read_exact(&mut fbuf).map_err(io_err)?;
        let footer = parse_footer(&fbuf)?;

        let toc_len_u64 = footer_offset - header.toc_offset;
        if toc_len_u64 > MAX_MANIFEST_BYTES as u64 {
            return Err(oxp_err("OXP1 TOC exceeds maximum size"));
        }
        let toc_len =
            usize::try_from(toc_len_u64).map_err(|_| oxp_err("OXP1 TOC size overflow"))?;
        file.seek(SeekFrom::Start(header.toc_offset))
            .map_err(io_err)?;
        let mut toc_bytes = vec![0u8; toc_len];
        file.read_exact(&mut toc_bytes).map_err(io_err)?;
        if crc32fast::hash(&toc_bytes) != footer.toc_crc32 {
            return Err(oxp_err("OXP1 TOC CRC32 mismatch"));
        }
        let entries = parse_toc(&toc_bytes, &header)?;
        let entry0 = &entries[0];
        if entry0.data_offset != header.manifest_offset || entry0.stored_size != header.manifest_len
        {
            return Err(oxp_err("OXP1 header manifest bounds disagree with entry 0"));
        }
        file.seek(SeekFrom::Start(entry0.data_offset))
            .map_err(io_err)?;
        let mut mbuf = vec![0u8; entry0.stored_size as usize];
        file.read_exact(&mut mbuf).map_err(io_err)?;
        if sha256_bytes(&mbuf) != entry0.raw_sha256 {
            return Err(oxp_err("OXP1 oxp.json SHA-256 mismatch"));
        }
        let manifest: OxpManifest = serde_json::from_slice(&mbuf)
            .map_err(|e| oxp_err(format!("invalid oxp.json manifest: {e}")))?;
        validate_manifest(&manifest)?;
        Ok(Self {
            path: path.to_path_buf(),
            header,
            footer,
            entries,
            manifest,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn header(&self) -> &OxpHeader {
        &self.header
    }

    pub fn manifest(&self) -> &OxpManifest {
        &self.manifest
    }

    pub fn entries(&self) -> &[TocEntry] {
        &self.entries
    }

    pub fn archive_sha256_hex(&self) -> String {
        hex_encode(&self.footer.archive_sha256)
    }

    pub fn read_entry(&self, rel_path: &str) -> Result<Vec<u8>, OxitoneError> {
        let entry = self
            .entries
            .iter()
            .find(|e| e.path == rel_path)
            .ok_or_else(|| {
                OxitoneError::new(
                    codes::ASSET_UNAVAILABLE,
                    format!("missing OXP entry {rel_path:?}"),
                )
            })?;
        let mut file = File::open(&self.path).map_err(io_err)?;
        read_and_verify_entry(&mut file, entry)
    }

    /// Full cryptographic verification: whole-archive SHA-256, every entry's
    /// raw SHA-256, and cross-check of every manifest target/UI/types/preset digest.
    pub fn verify_full(&self) -> Result<(), OxitoneError> {
        let mut file = File::open(&self.path).map_err(io_err)?;
        let actual_len = file.metadata().map_err(io_err)?.len();
        if actual_len != self.header.total_file_size {
            return Err(oxp_err("OXP1 file length changed on disk"));
        }
        let payload_len = self.header.total_file_size - FOOTER_SIZE as u64;
        let mut hasher = Sha256::new();
        let mut remaining = payload_len;
        let mut buf = [0u8; 65536];
        while remaining > 0 {
            let want = (buf.len() as u64).min(remaining) as usize;
            file.read_exact(&mut buf[..want]).map_err(io_err)?;
            hasher.update(&buf[..want]);
            remaining -= want as u64;
        }
        let computed: [u8; 32] = hasher.finalize().into();
        if computed != self.footer.archive_sha256 {
            return Err(oxp_err(
                "OXP1 archive SHA-256 mismatch (corrupted or tampered)",
            ));
        }
        for entry in &self.entries {
            let _ = read_and_verify_entry(&mut file, entry)?;
        }
        verify_manifest_digests(&self.manifest, |p| {
            self.entries
                .iter()
                .find(|e| e.path == p)
                .map(|e| hex_encode(&e.raw_sha256))
        })
    }
}

fn read_and_verify_entry(file: &mut File, entry: &TocEntry) -> Result<Vec<u8>, OxitoneError> {
    file.seek(SeekFrom::Start(entry.data_offset))
        .map_err(io_err)?;
    let stored_len =
        usize::try_from(entry.stored_size).map_err(|_| oxp_err("OXP1 stored size overflow"))?;
    let mut stored = vec![0u8; stored_len];
    file.read_exact(&mut stored).map_err(io_err)?;
    let raw = match entry.compression {
        Compression::Store => stored,
        Compression::DeflateRaw => {
            let limit = entry.uncompressed_size.saturating_add(1);
            let mut dec = DeflateDecoder::new(&stored[..]).take(limit);
            let init_cap = usize::try_from(entry.uncompressed_size.min(1024 * 1024)).unwrap_or(0);
            let mut out = Vec::with_capacity(init_cap);
            dec.read_to_end(&mut out)
                .map_err(|e| oxp_err(format!("OXP1 deflate error on {:?}: {e}", entry.path)))?;
            if out.len() as u64 > entry.uncompressed_size {
                return Err(oxp_err(format!(
                    "OXP1 deflate output exceeds declared uncompressed size for {:?}",
                    entry.path
                )));
            }
            out
        }
    };
    if raw.len() as u64 != entry.uncompressed_size {
        return Err(oxp_err(format!(
            "OXP1 uncompressed size mismatch for {:?}",
            entry.path
        )));
    }
    if sha256_bytes(&raw) != entry.raw_sha256 {
        return Err(oxp_err(format!(
            "OXP1 SHA-256 mismatch for {:?}",
            entry.path
        )));
    }
    Ok(raw)
}

pub(crate) fn verify_manifest_digests(
    manifest: &OxpManifest,
    lookup_sha: impl Fn(&str) -> Option<String>,
) -> Result<(), OxitoneError> {
    let check = |path: &str, expected: &str| -> Result<(), OxitoneError> {
        let actual = lookup_sha(path)
            .ok_or_else(|| oxp_err(format!("OXP manifest references missing entry {path:?}")))?;
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(oxp_err(format!(
                "OXP manifest SHA-256 mismatch for {path:?}"
            )));
        }
        Ok(())
    };
    for art in manifest.targets.values() {
        check(&art.entry, &art.sha256)?;
    }
    if let Some(ui) = &manifest.ui {
        if let Some(decl) = &ui.declarative {
            check(&decl.entry, &decl.sha256)?;
        }
        if let Some(native) = &ui.native {
            for asset in native.values() {
                check(&asset.entry, &asset.sha256)?;
            }
        }
    }
    if let Some(types) = &manifest.types {
        check(&types.entry, &types.sha256)?;
    }
    if let Some(presets) = &manifest.presets {
        for preset in presets {
            check(&preset.entry, &preset.sha256)?;
        }
    }
    Ok(())
}
