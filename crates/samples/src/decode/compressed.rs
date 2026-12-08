//! Offline decode of compressed assets (FLAC, MP3, MP4/M4A audio tracks, Ogg Vorbis) via
//! symphonia. This is the "import → cached PCM" path of
//! `06-format-and-export.md` §Sample 导入策略; the realtime engine never sees
//! compressed bytes.

use std::io::Cursor;

use oxitone_core::error::codes;
use oxitone_core::wire::SampleFormat;
use oxitone_core::OxitoneError;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use crate::decode::{asset_err, deinterleave, unsupported};
use crate::types::{ChannelLayoutAction, DecodedSample, SampleMetadata};

/// Pinned symphonia version recorded in sample metadata; keep in sync with
/// the dependency in `crates/samples/Cargo.toml`.
const SYMPHONIA_VERSION: &str = "0.5";

fn corrupt(message: impl Into<String>) -> OxitoneError {
    asset_err(codes::ASSET_UNAVAILABLE, message)
}

/// `gapless` honours container start/end trim metadata (Ogg granule position,
/// MP3 LAME/Xing delay+padding, MP4/M4A edit lists) so compressed imports keep
/// tight transient alignment.
pub(crate) fn decode_compressed(
    bytes: &[u8],
    format_kind: SampleFormat,
) -> Result<DecodedSample, OxitoneError> {
    if format_kind == SampleFormat::Aac {
        #[cfg(feature = "decode-aac")]
        return super::adts::decode_adts(bytes, SYMPHONIA_VERSION);
        #[cfg(not(feature = "decode-aac"))]
        return Err(unsupported("AAC decoding is not enabled in this build"));
    }
    let gapless = true;
    let mut hint = Hint::new();
    match format_kind {
        SampleFormat::Flac => {
            hint.with_extension("flac");
        }
        SampleFormat::Mp3 => {
            hint.with_extension("mp3");
        }
        SampleFormat::Mp4 => {
            hint.with_extension("mp4");
        }
        SampleFormat::M4a => {
            hint.with_extension("m4a");
        }
        SampleFormat::Aac => {
            hint.with_extension("aac");
        }
        SampleFormat::Ogg => {
            hint.with_extension("ogg");
        }
        SampleFormat::Wav | SampleFormat::Aiff => {}
    }
    let source = Cursor::new(bytes.to_vec());
    let mss = MediaSourceStream::new(Box::new(source), Default::default());
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions {
                enable_gapless: gapless,
                ..FormatOptions::default()
            },
            &MetadataOptions::default(),
        )
        .map_err(|e| unsupported(format!("unrecognized compressed audio container: {e}")))?;
    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or_else(|| corrupt("container has no audio track"))?;
    let track_id = track.id;
    let source_bit_depth = track
        .codec_params
        .bits_per_sample
        .and_then(|b| u8::try_from(b).ok())
        .filter(|&b| b > 0);
    let codec = track.codec_params.codec;
    let decoder_name = symphonia::default::get_codecs()
        .get_codec(codec)
        .map(|d| d.short_name)
        .unwrap_or("unknown");
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| unsupported(format!("unsupported codec in container: {e}")))?;

    let mut interleaved: Vec<f32> = Vec::new();
    let mut channels = 0usize;
    let mut sample_rate = 0u32;
    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(SymphoniaError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                break
            }
            Err(SymphoniaError::IoError(_)) => break,
            Err(e) => return Err(corrupt(format!("container demux failed: {e}"))),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let audio = match decoder.decode(&packet) {
            Ok(audio) => audio,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(e) => return Err(corrupt(format!("codec decode failed: {e}"))),
        };
        let spec = *audio.spec();
        if channels == 0 {
            channels = spec.channels.count();
            sample_rate = spec.rate;
        } else if spec.channels.count() != channels || spec.rate != sample_rate {
            return Err(corrupt(
                "stream changes channel count or sample rate mid-file",
            ));
        }
        let mut buffer = SampleBuffer::<f32>::new(audio.capacity() as u64, spec);
        buffer.copy_interleaved_ref(audio);
        interleaved.extend_from_slice(buffer.samples());
    }
    if channels == 0 {
        return Err(corrupt("compressed asset decoded to zero frames"));
    }
    if !interleaved.iter().all(|v| v.is_finite()) {
        return Err(corrupt("compressed asset decoded non-finite samples"));
    }
    if format_kind == SampleFormat::Ogg {
        // An Ogg stream's last granule position is its exact length; the
        // demuxer misses the end trim when the stream is a single page.
        if let Some(total) = ogg_final_granule(bytes) {
            interleaved.truncate(
                (total as usize)
                    .saturating_mul(channels)
                    .min(interleaved.len()),
            );
        }
    } else if matches!(format_kind, SampleFormat::M4a | SampleFormat::Mp4) {
        if let Some((delay, total)) = mp4_itunsmpb_trim(bytes) {
            let start = (delay as usize).saturating_mul(channels);
            let len = (total as usize).saturating_mul(channels);
            if start < interleaved.len() && len > 0 && start + len <= interleaved.len() {
                interleaved.drain(..start);
                interleaved.truncate(len);
            }
        }
    }
    Ok(DecodedSample {
        channels: deinterleave(&interleaved, channels),
        sample_rate,
        loop_points: None,
        metadata: SampleMetadata {
            sha256: String::new(),
            format: format_kind,
            source_sample_rate: sample_rate,
            source_channels: channels as u8,
            source_bit_depth,
            channel_layout_action: ChannelLayoutAction::Kept,
            decoder: Some(format!("symphonia {SYMPHONIA_VERSION}/{decoder_name}")),
        },
    })
}

/// The absolute granule position of the last Ogg page (`OggS`, version 0),
/// which for Vorbis is the number of PCM frames in the stream.
fn ogg_final_granule(bytes: &[u8]) -> Option<u64> {
    let mut at = bytes.len().checked_sub(27)?;
    loop {
        if &bytes[at..at + 4] == b"OggS" && bytes[at + 4] == 0 {
            let granule = i64::from_le_bytes(bytes[at + 6..at + 14].try_into().ok()?);
            return u64::try_from(granule).ok();
        }
        at = at.checked_sub(1)?;
    }
}

/// Extract `(encoder_delay_frames, original_total_frames)` from an MP4/M4A
/// `iTunSMPB` freeform atom (`data` payload contains space-separated hex values:
/// `00000000 <delay> <padding> <total_frames> ...`).
fn mp4_itunsmpb_trim(bytes: &[u8]) -> Option<(u64, u64)> {
    const TAG: &[u8] = b"iTunSMPB";
    let pos = bytes.windows(TAG.len()).position(|w| w == TAG)?;
    let rest = &bytes[pos + TAG.len()..];
    let data_off = rest.windows(4).position(|w| w == b"data")?;
    if data_off < 4 || rest.len() < data_off + 12 {
        return None;
    }
    let box_len = u32::from_be_bytes(rest[data_off - 4..data_off].try_into().ok()?) as usize;
    if box_len <= 16 || data_off - 4 + box_len > rest.len() {
        return None;
    }
    let payload = std::str::from_utf8(&rest[data_off + 12..data_off - 4 + box_len]).ok()?;
    let mut fields = payload.split_whitespace();
    let _reserved = fields.next()?;
    let delay = u64::from_str_radix(fields.next()?, 16).ok()?;
    let _padding = u64::from_str_radix(fields.next()?, 16).ok()?;
    let total = u64::from_str_radix(fields.next()?, 16).ok()?;
    (total > 0).then_some((delay, total))
}
