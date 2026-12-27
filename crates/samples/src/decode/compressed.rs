//! Offline decode of compressed assets (FLAC, MP3, MP4/M4A audio tracks, Ogg Vorbis) via
//! symphonia. This is the "import → cached PCM" path of
//! `06-format-and-export.md` §Sample 导入策略; the realtime engine never sees
//! compressed bytes.

use std::io::Cursor;

use oxitone_core::error::codes;
use oxitone_core::wire::SampleFormat;
use oxitone_core::OxitoneError;
use symphonia::core::audio::Channels;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

use crate::decode::{asset_err, deinterleave, unsupported};
use crate::types::{ChannelLayoutAction, DecodedSample, SampleMetadata};

/// Pinned symphonia version recorded in sample metadata; keep in sync with
/// the dependency in `crates/samples/Cargo.toml`.
const SYMPHONIA_VERSION: &str = "0.6";

fn corrupt(message: impl Into<String>) -> OxitoneError {
    asset_err(codes::ASSET_UNAVAILABLE, message)
}

/// Packet trimming honours container start/end metadata (Ogg granule position,
/// MP3 LAME/Xing delay+padding, MP4/M4A edit lists) so compressed imports keep
/// tight transient alignment.
pub(crate) fn decode_compressed(
    bytes: &[u8],
    format_kind: SampleFormat,
) -> Result<(DecodedSample, u64), OxitoneError> {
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
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|e| unsupported(format!("unrecognized compressed audio container: {e}")))?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| corrupt("container has no audio track"))?;
    let track_id = track.id;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|params| params.audio())
        .ok_or_else(|| unsupported("missing audio codec parameters"))?;
    let source_bit_depth = params
        .bits_per_sample
        .and_then(|b| u8::try_from(b).ok())
        .filter(|&b| b > 0);
    let decoder_name = symphonia::default::get_codecs()
        .get_audio_decoder(params.codec)
        .map(|d| d.codec.info.short_name)
        .unwrap_or("unknown");
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(|e| unsupported(format!("unsupported codec in container: {e}")))?;

    let mut interleaved: Vec<f32> = Vec::new();
    let mut channels = 0usize;
    let mut sample_rate = 0u32;
    let mut layout = Channels::None;
    while let Some(packet) = format
        .next_packet()
        .map_err(|e| corrupt(format!("container demux failed: {e}")))?
    {
        if packet.track_id != track_id {
            continue;
        }
        let audio = match decoder.decode(&packet) {
            Ok(audio) => audio,
            Err(e) => return Err(corrupt(format!("codec decode failed: {e}"))),
        };
        let spec = audio.spec();
        if channels == 0 {
            layout = spec.channels().clone();
            channels = layout.count();
            if !(1..=u8::MAX as usize).contains(&channels) {
                return Err(unsupported("invalid compressed channel count"));
            }
            sample_rate = spec.rate();
        } else if spec.channels() != &layout || spec.rate() != sample_rate {
            return Err(corrupt(
                "stream changes channel layout or sample rate mid-file",
            ));
        }
        let start = interleaved.len();
        interleaved.resize(start + audio.samples_interleaved(), 0.0);
        audio.copy_to_slice_interleaved(&mut interleaved[start..]);
    }
    if channels == 0 || interleaved.is_empty() {
        return Err(corrupt("compressed asset decoded to zero frames"));
    }
    if !interleaved.iter().all(|v| v.is_finite()) {
        return Err(corrupt("compressed asset decoded non-finite samples"));
    }
    if format_kind == SampleFormat::Ogg {
        // An Ogg stream's last granule position is its exact length; the
        // demuxer misses the end trim when the stream is a single page.
        if let Some(total) = ogg_final_granule(bytes) {
            let max_samples = usize::try_from(total)
                .unwrap_or(usize::MAX)
                .saturating_mul(channels);
            interleaved.truncate(max_samples.min(interleaved.len()));
        }
    } else if matches!(format_kind, SampleFormat::M4a | SampleFormat::Mp4) {
        if let Some((delay, padding, total)) = mp4_itunsmpb_trim(bytes) {
            let start = usize::try_from(delay)
                .unwrap_or(usize::MAX)
                .saturating_mul(channels);
            let pad = usize::try_from(padding)
                .unwrap_or(usize::MAX)
                .saturating_mul(channels);
            let len = usize::try_from(total)
                .unwrap_or(usize::MAX)
                .saturating_mul(channels);
            let actual = interleaved.len();
            if len > 0 && len < usize::MAX {
                // Only strip leading priming `delay` if the demuxer has not already
                // applied the MP4 `elst` media_time offset (`actual >= start + len`
                // and `actual > len + pad`).
                if start > 0
                    && actual >= start.saturating_add(len)
                    && actual > len.saturating_add(pad)
                {
                    interleaved.drain(..start);
                    interleaved.truncate(len);
                } else if actual > len
                    && actual <= len.saturating_add(pad).saturating_add(channels * 2)
                {
                    interleaved.truncate(len);
                }
            }
        }
    }
    let mask = match layout {
        Channels::Positioned(positions) => positions.bits(),
        Channels::Discrete(_) => 0,
        _ => return Err(unsupported("unsupported compressed channel layout")),
    };
    Ok((
        DecodedSample {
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
        },
        mask,
    ))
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

/// Extract `(encoder_delay_frames, padding_frames, original_total_frames)` from an MP4/M4A
/// `iTunSMPB` freeform atom (`data` payload contains space-separated hex values:
/// `00000000 <delay> <padding> <total_frames> ...`).
fn mp4_itunsmpb_trim(bytes: &[u8]) -> Option<(u64, u64, u64)> {
    const TAG: &[u8] = b"iTunSMPB";
    let pos = bytes.windows(TAG.len()).position(|w| w == TAG)?;
    let rest = &bytes[pos + TAG.len()..];
    let search_window = &rest[..rest.len().min(32)];
    let data_off = search_window.windows(4).position(|w| w == b"data")?;
    if data_off < 4 || rest.len() < data_off + 12 {
        return None;
    }
    let box_len = u32::from_be_bytes(rest[data_off - 4..data_off].try_into().ok()?) as usize;
    let box_end = (data_off - 4).checked_add(box_len)?;
    if box_len <= 16 || box_end > rest.len() {
        return None;
    }
    let payload = std::str::from_utf8(&rest[data_off + 12..box_end]).ok()?;
    let mut fields = payload.split_whitespace();
    let _reserved = fields.next()?;
    let delay = u64::from_str_radix(fields.next()?, 16).ok()?;
    let padding = u64::from_str_radix(fields.next()?, 16).ok()?;
    let total = u64::from_str_radix(fields.next()?, 16).ok()?;
    (total > 0).then_some((delay, padding, total))
}
