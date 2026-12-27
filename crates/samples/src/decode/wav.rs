//! RIFF/WAVE decoder: PCM 8/12/16/20/24/32-bit integer, 32/64-bit IEEE float,
//! WAVE_FORMAT_EXTENSIBLE, and `smpl` chunk loop points.

use oxitone_core::OxitoneError;

mod reader;
pub use reader::PcmWavReader;

use crate::decode::{asset_err, unsupported};
use crate::types::{ChannelLayoutAction, DecodedSample, LoopPoints, SampleMetadata};

use oxitone_core::error::codes;

const TAG_PCM: u16 = 0x0001;
const TAG_FLOAT: u16 = 0x0003;
const TAG_EXTENSIBLE: u16 = 0xFFFE;
const GUID_TAIL: [u8; 14] = [
    0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];

struct Fmt {
    tag: u16,
    channels: usize,
    sample_rate: u32,
    bits: u16,
    valid_bits: u16,
    mask: u64,
}

fn le_u16(b: &[u8]) -> u16 {
    u16::from_le_bytes([b[0], b[1]])
}

fn le_u32(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

fn parse_fmt(body: &[u8]) -> Result<Fmt, OxitoneError> {
    if body.len() < 16 {
        return Err(asset_err(
            codes::ASSET_UNAVAILABLE,
            "truncated WAV fmt chunk",
        ));
    }
    let mut tag = le_u16(&body[0..2]);
    let channels = le_u16(&body[2..4]) as usize;
    let sample_rate = le_u32(&body[4..8]);
    let bits = le_u16(&body[14..16]);
    let mut valid_bits = bits;
    let mut mask = 0;
    if channels == 0 || channels > u8::MAX as usize || sample_rate == 0 {
        return Err(asset_err(
            codes::ASSET_UNAVAILABLE,
            "WAV fmt chunk with invalid channel count or sample rate",
        ));
    }
    if tag == TAG_EXTENSIBLE {
        if body.len() < 40 || le_u16(&body[16..18]) < 22 {
            return Err(asset_err(
                codes::ASSET_UNAVAILABLE,
                "truncated WAVE_FORMAT_EXTENSIBLE fmt chunk",
            ));
        }
        mask = u64::from(le_u32(&body[20..24]));
        valid_bits = le_u16(&body[18..20]);
        if valid_bits == 0 || valid_bits > bits {
            return Err(unsupported("invalid WAV valid-bit count"));
        }
        // Extensible PCM is left aligned within the container. Decode using
        // container width so both stride and normalization remain correct.
        let sub = &body[24..40];
        if sub[2..] != GUID_TAIL {
            return Err(unsupported("unsupported WAVE extensible sub-format GUID"));
        }
        tag = le_u16(&sub[0..2]);
    }
    match tag {
        TAG_PCM if matches!(bits, 8 | 12 | 16 | 20 | 24 | 32) => {}
        TAG_FLOAT if matches!(bits, 32 | 64) && bits == valid_bits => {}
        TAG_PCM | TAG_FLOAT => {
            return Err(unsupported(format!(
                "unsupported WAV bit depth {bits} for format tag {tag}"
            )))
        }
        other => {
            return Err(unsupported(format!(
                "unsupported WAV format tag {other:#06x}"
            )))
        }
    }
    let stride = channels * usize::from(bits.div_ceil(8));
    if usize::from(le_u16(&body[12..14])) != stride {
        return Err(unsupported("WAV block alignment does not match PCM width"));
    }
    Ok(Fmt {
        mask,
        tag,
        channels,
        sample_rate,
        bits,
        valid_bits,
    })
}

fn parse_smpl(body: &[u8], frames: u64) -> Option<LoopPoints> {
    if body.len() < 36 {
        return None;
    }
    let count = le_u32(&body[28..32]) as usize;
    for i in 0..count {
        let base = 36 + i * 24;
        if base + 24 > body.len() {
            break;
        }
        if le_u32(&body[base + 4..base + 8]) != 0 {
            continue;
        }
        let start = le_u32(&body[base + 8..base + 12]) as u64;
        // RIFF smpl stores an inclusive endpoint; internal loops are half-open.
        let end = (le_u32(&body[base + 12..base + 16]) as u64 + 1).min(frames);
        if start < end {
            return Some(LoopPoints {
                start_frame: start,
                end_frame: end,
            });
        }
    }
    None
}

fn decode_into(
    fmt: &Fmt,
    data: &[u8],
    out: &mut [Vec<f32>],
    offset: usize,
) -> Result<(), OxitoneError> {
    let bytes_per = fmt.bits.div_ceil(8) as usize;
    let stride = bytes_per * fmt.channels;
    for frame in 0..data.len() / stride {
        for (ch, plane) in out.iter_mut().enumerate() {
            let base = (frame * fmt.channels + ch) * bytes_per;
            let b = &data[base..base + bytes_per];
            let sample = match (fmt.tag, fmt.bits) {
                (TAG_PCM, _) => super::pcm::integer(b, fmt.valid_bits, true, fmt.bits == 8),
                (TAG_FLOAT, 32) => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                (TAG_FLOAT, 64) => {
                    f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]) as f32
                }
                _ => unreachable!("fmt validated in parse_fmt"),
            };
            if !sample.is_finite() {
                return Err(unsupported("WAV contains non-finite float samples"));
            }
            plane[offset + frame] = sample;
        }
    }
    Ok(())
}

pub(super) fn decode_wav(
    bytes: &[u8],
    max_pcm_bytes: usize,
) -> Result<(DecodedSample, super::layout::Order), OxitoneError> {
    let wav = PcmWavReader::new(std::io::Cursor::new(bytes))?;
    super::check_pcm_size(wav.frames() as u64, wav.channels(), max_pcm_bytes)?;
    let smpl = wav.smpl.clone().map(|range| &bytes[range]);
    let mut channels = wav.planes()?;
    let fmt = wav.fmt;
    decode_into(&fmt, &bytes[wav.data], &mut channels, 0)?;
    let frames = channels[0].len() as u64;
    Ok((
        DecodedSample {
            channels,
            sample_rate: fmt.sample_rate,
            loop_points: smpl.and_then(|body| parse_smpl(body, frames)),
            metadata: SampleMetadata {
                sha256: String::new(),
                format: oxitone_core::wire::SampleFormat::Wav,
                source_sample_rate: fmt.sample_rate,
                source_channels: fmt.channels as u8,
                source_bit_depth: Some(fmt.valid_bits as u8),
                channel_layout_action: ChannelLayoutAction::Kept,
                decoder: None,
            },
        },
        super::layout::Order::Mask(fmt.mask),
    ))
}
