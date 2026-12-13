//! Memory-mapped ZIP / ZIP64 reader for PyTorch `.ckpt` archives (zero-copy for STORED tensor blobs).

use std::borrow::Cow;
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use flate2::read::DeflateDecoder;
use memmap2::Mmap;

use crate::metal::{StemError, StemResult};

#[derive(Clone, Copy)]
struct ZipEntryMeta {
    method: u16,
    compressed_size: u64,
    uncompressed_size: u64,
    local_header_offset: u64,
}

pub struct MappedZipArchive {
    mmap: Mmap,
    entries: HashMap<String, ZipEntryMeta>,
}

impl MappedZipArchive {
    pub fn open(path: &Path) -> StemResult<Self> {
        let file = File::open(path)?;
        let mmap = unsafe { Mmap::map(&file)? };
        let entries = parse_central_directory(&mmap)?;
        Ok(Self { mmap, entries })
    }

    pub fn entry_names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    pub fn read_entry(&self, name: &str) -> StemResult<Cow<'_, [u8]>> {
        let meta = self
            .entries
            .get(name)
            .ok_or_else(|| StemError::Weights(format!("Missing ZIP entry: {name}")))?;
        let lh = meta.local_header_offset as usize;
        if lh + 30 > self.mmap.len() || read_u32(&self.mmap, lh) != 0x0403_4b50 {
            return Err(StemError::Weights(format!(
                "Corrupt ZIP local header for {name}"
            )));
        }
        let name_len = read_u16(&self.mmap, lh + 26) as usize;
        let extra_len = read_u16(&self.mmap, lh + 28) as usize;
        let data_start = lh + 30 + name_len + extra_len;
        let data_end = data_start
            .checked_add(meta.compressed_size as usize)
            .filter(|&e| e <= self.mmap.len())
            .ok_or_else(|| StemError::Weights(format!("Truncated ZIP data for {name}")))?;
        let raw = &self.mmap[data_start..data_end];

        match meta.method {
            0 => Ok(Cow::Borrowed(raw)),
            8 => {
                let mut out = Vec::with_capacity(meta.uncompressed_size as usize);
                DeflateDecoder::new(raw).read_to_end(&mut out)?;
                Ok(Cow::Owned(out))
            }
            other => Err(StemError::Weights(format!(
                "Unsupported ZIP compression method {other} for {name}"
            ))),
        }
    }
}

fn read_u16(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([buf[off], buf[off + 1]])
}

fn read_u32(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

fn read_u64(buf: &[u8], off: usize) -> u64 {
    u64::from_le_bytes(buf[off..off + 8].try_into().unwrap())
}

fn parse_central_directory(buf: &[u8]) -> StemResult<HashMap<String, ZipEntryMeta>> {
    if buf.len() < 22 {
        return Err(StemError::Weights(
            "File too small to be a ZIP archive".into(),
        ));
    }
    let min_eocd = buf.len().saturating_sub(65_557);
    let mut eocd_pos = None;
    for pos in (min_eocd..=buf.len() - 22).rev() {
        if read_u32(buf, pos) == 0x0605_4b50 {
            eocd_pos = Some(pos);
            break;
        }
    }
    let eocd = eocd_pos.ok_or_else(|| StemError::Weights("ZIP EOCD signature not found".into()))?;

    let mut entry_count = read_u16(buf, eocd + 10) as u64;
    let mut cd_size = read_u32(buf, eocd + 12) as u64;
    let mut cd_offset = read_u32(buf, eocd + 16) as u64;

    if eocd >= 20 && read_u32(buf, eocd - 20) == 0x0706_4b50 {
        let z64_eocd = read_u64(buf, eocd - 12) as usize;
        if z64_eocd + 56 <= buf.len() && read_u32(buf, z64_eocd) == 0x0606_4b50 {
            entry_count = read_u64(buf, z64_eocd + 32);
            cd_size = read_u64(buf, z64_eocd + 40);
            cd_offset = read_u64(buf, z64_eocd + 48);
        }
    }

    let cd_end = (cd_offset + cd_size) as usize;
    if cd_end > buf.len() {
        return Err(StemError::Weights(
            "ZIP central directory out of bounds".into(),
        ));
    }

    let mut entries = HashMap::with_capacity(entry_count as usize);
    let mut cur = cd_offset as usize;
    while cur + 46 <= cd_end {
        if read_u32(buf, cur) != 0x0201_4b50 {
            break;
        }
        let method = read_u16(buf, cur + 10);
        let mut comp_sz = read_u32(buf, cur + 20) as u64;
        let mut uncomp_sz = read_u32(buf, cur + 24) as u64;
        let name_len = read_u16(buf, cur + 28) as usize;
        let extra_len = read_u16(buf, cur + 30) as usize;
        let comment_len = read_u16(buf, cur + 32) as usize;
        let mut lh_off = read_u32(buf, cur + 42) as u64;

        let name_start = cur + 46;
        let extra_start = name_start + name_len;
        let next = extra_start + extra_len + comment_len;
        if next > cd_end {
            return Err(StemError::Weights(
                "Truncated ZIP central directory entry".into(),
            ));
        }
        let name = String::from_utf8_lossy(&buf[name_start..extra_start]).into_owned();

        // Parse ZIP64 extra field (0x0001) when 32-bit fields overflow.
        let mut ex = extra_start;
        while ex + 4 <= extra_start + extra_len {
            let tag = read_u16(buf, ex);
            let sz = read_u16(buf, ex + 2) as usize;
            let mut field = ex + 4;
            let field_end = (field + sz).min(extra_start + extra_len);
            if tag == 0x0001 {
                if uncomp_sz == 0xFFFF_FFFF && field + 8 <= field_end {
                    uncomp_sz = read_u64(buf, field);
                    field += 8;
                }
                if comp_sz == 0xFFFF_FFFF && field + 8 <= field_end {
                    comp_sz = read_u64(buf, field);
                    field += 8;
                }
                if lh_off == 0xFFFF_FFFF && field + 8 <= field_end {
                    lh_off = read_u64(buf, field);
                }
            }
            ex += 4 + sz;
        }

        entries.insert(
            name,
            ZipEntryMeta {
                method,
                compressed_size: comp_sz,
                uncompressed_size: uncomp_sz,
                local_header_offset: lh_off,
            },
        );
        cur = next;
    }
    Ok(entries)
}
