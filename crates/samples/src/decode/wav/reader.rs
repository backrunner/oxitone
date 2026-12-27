//! Read metadata before allocating PCM. Shared by the in-memory importer and
//! file-based plugin host, which enforces its own sample and channel budgets.
use super::{asset_err, decode_into, le_u32, parse_fmt, unsupported, Fmt};
use oxitone_core::{codes, OxitoneError};
use std::io::{Read, Seek, SeekFrom};
use std::ops::Range;

fn unavailable(error: std::io::Error) -> OxitoneError {
    asset_err(codes::ASSET_UNAVAILABLE, error.to_string())
}

fn read_at(
    reader: &mut (impl Read + Seek),
    offset: usize,
    dst: &mut [u8],
) -> Result<(), OxitoneError> {
    reader
        .seek(SeekFrom::Start(offset as u64))
        .map_err(unavailable)?;
    reader.read_exact(dst).map_err(unavailable)
}

fn chunk_header(
    reader: &mut (impl Read + Seek),
    offset: usize,
    len: usize,
) -> Result<bool, OxitoneError> {
    if len.saturating_sub(offset) < 8 {
        return Ok(false);
    }
    let mut header = [0; 8];
    read_at(reader, offset, &mut header)?;
    Ok(header[..4].iter().all(|b| (0x20..=0x7e).contains(b))
        && le_u32(&header[4..]) as usize <= len - offset - 8)
}

/// A checked PCM WAV descriptor. Reading the header does not allocate the data
/// chunk. No sample-rate conversion, layout folding or normalization is applied.
pub struct PcmWavReader<R> {
    reader: R,
    pub(super) fmt: Fmt,
    pub(super) data: Range<usize>,
    pub(super) smpl: Option<Range<usize>>,
    stride: usize,
}

impl<R: Read + Seek> PcmWavReader<R> {
    pub fn new(mut reader: R) -> Result<Self, OxitoneError> {
        let len = usize::try_from(reader.seek(SeekFrom::End(0)).map_err(unavailable)?)
            .map_err(|_| unsupported("WAV exceeds addressable range"))?;
        let mut header = [0; 12];
        read_at(&mut reader, 0, &mut header)?;
        if &header[..4] != b"RIFF" || &header[8..] != b"WAVE" {
            return Err(unsupported("not a RIFF/WAVE file"));
        }
        let mut fmt = None;
        let mut data = None;
        let mut smpl = None;
        let mut offset = 12;
        while len.saturating_sub(offset) >= 8 {
            read_at(&mut reader, offset, &mut header[..8])?;
            let size = le_u32(&header[4..8]) as usize;
            let start = offset + 8;
            let end = start
                .checked_add(size)
                .filter(|&end| end <= len)
                .ok_or_else(|| {
                    asset_err(
                        codes::ASSET_UNAVAILABLE,
                        format!("truncated WAV chunk at offset {offset}"),
                    )
                })?;
            match &header[..4] {
                b"fmt " => {
                    let mut fields = [0; 40];
                    let body = &mut fields[..size.min(40)];
                    read_at(&mut reader, start, body)?;
                    fmt = Some(parse_fmt(body)?);
                }
                b"data" => data = Some(start..end),
                b"smpl" => smpl = Some(start..end),
                _ => {}
            }
            // Prefer word-aligned RIFF. Some writers omit an odd chunk's pad.
            offset = if size & 1 != 0
                && end < len
                && (chunk_header(&mut reader, end + 1, len)?
                    || !chunk_header(&mut reader, end, len)?)
            {
                end + 1
            } else {
                end
            };
        }
        let fmt =
            fmt.ok_or_else(|| asset_err(codes::ASSET_UNAVAILABLE, "WAV file without fmt chunk"))?;
        let data =
            data.ok_or_else(|| asset_err(codes::ASSET_UNAVAILABLE, "WAV file without data chunk"))?;
        let stride = fmt.channels * usize::from(fmt.bits.div_ceil(8));
        if data.is_empty() || !data.len().is_multiple_of(stride) {
            return Err(asset_err(
                codes::ASSET_UNAVAILABLE,
                "empty or incomplete WAV PCM frame",
            ));
        }
        if fmt.mask != 0 && fmt.mask.count_ones() as usize != fmt.channels {
            return Err(unsupported("channel mask does not match PCM planes"));
        }
        Ok(Self {
            reader,
            fmt,
            data,
            smpl,
            stride,
        })
    }

    pub fn channels(&self) -> usize {
        self.fmt.channels
    }
    pub fn sample_rate(&self) -> u32 {
        self.fmt.sample_rate
    }
    pub fn frames(&self) -> usize {
        self.data.len() / self.stride
    }

    pub(super) fn planes(&self) -> Result<Vec<Vec<f32>>, OxitoneError> {
        let mut planes = Vec::with_capacity(self.channels());
        for _ in 0..self.channels() {
            let mut plane = Vec::new();
            plane.try_reserve_exact(self.frames()).map_err(|_| {
                asset_err(codes::BUDGET_EXCEEDED, "insufficient memory for WAV PCM")
            })?;
            plane.resize(self.frames(), 0.);
            planes.push(plane);
        }
        Ok(planes)
    }

    /// Read planar float32 with a limit in scalar samples, using bounded scratch.
    pub fn read_planar(mut self, max_samples: usize) -> Result<Vec<Vec<f32>>, OxitoneError> {
        if self.frames() > max_samples / self.channels() {
            return Err(asset_err(
                codes::BUDGET_EXCEEDED,
                "decoded WAV exceeds sample budget",
            ));
        }
        let mut out = self.planes()?;
        self.reader
            .seek(SeekFrom::Start(self.data.start as u64))
            .map_err(unavailable)?;
        let block = (64 * 1024 / self.stride).min(self.frames());
        let mut scratch = vec![0; block * self.stride];
        for at in (0..self.frames()).step_by(block) {
            let bytes = &mut scratch[..(self.frames() - at).min(block) * self.stride];
            self.reader.read_exact(bytes).map_err(unavailable)?;
            decode_into(&self.fmt, bytes, &mut out, at)?;
        }
        Ok(out)
    }
}
