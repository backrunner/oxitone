//! Offline decode of compressed assets (MP3, MP4/M4A audio tracks, AAC, Ogg Vorbis) via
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
use symphonia::core::formats::well_known::{
    FORMAT_ID_ADTS, FORMAT_ID_ISOMP4, FORMAT_ID_MP3, FORMAT_ID_OGG,
};
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

use crate::decode::{asset_err, unsupported};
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
pub(super) fn decode_compressed(
    bytes: &[u8],
    format_kind: SampleFormat,
    max_pcm_bytes: usize,
) -> Result<(DecodedSample, super::layout::Order), OxitoneError> {
    let mut hint = Hint::new();
    match format_kind {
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
        SampleFormat::Wav | SampleFormat::Aiff | SampleFormat::Flac => {}
    }
    let source = Cursor::new(bytes);
    let mss = MediaSourceStream::new(Box::new(source), Default::default());
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|e| unsupported(format!("unrecognized compressed audio container: {e}")))?;
    // The probe treats extensions as hints. Incorrect declarations would
    // otherwise select the wrong trim rules and poison sample provenance.
    if !matches!(
        (format_kind, format.format_info().format),
        (SampleFormat::Mp3, FORMAT_ID_MP3)
            | (SampleFormat::Aac, FORMAT_ID_ADTS)
            | (SampleFormat::Ogg, FORMAT_ID_OGG)
            | (SampleFormat::M4a | SampleFormat::Mp4, FORMAT_ID_ISOMP4)
    ) {
        return Err(unsupported(
            "declared sample format does not match audio container",
        ));
    }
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
    #[cfg(feature = "decode-mp4")]
    let is_alac = params.codec == symphonia::core::codecs::audio::well_known::CODEC_ID_ALAC;
    #[cfg(feature = "decode-mp4")]
    let source_bit_depth = if is_alac {
        // The ISO sample entry may report a generic width. The ALAC cookie
        // contains the actual precision, independent of the i32 decoder buffer.
        params
            .extra_data
            .as_deref()
            .and_then(|data| symphonia_common::apple::audio::alac::MagicCookie::read(data).ok())
            .map(|cookie| cookie.bit_depth)
            .or(source_bit_depth)
    } else {
        source_bit_depth
    };
    let decoder_name = symphonia::default::get_codecs()
        .get_audio_decoder(params.codec)
        .map(|d| d.codec.info.short_name)
        .unwrap_or("unknown");
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(|e| unsupported(format!("unsupported codec in container: {e}")))?;

    let mut planes = Vec::<Vec<f32>>::new();
    let mut block = Vec::<Vec<f32>>::new();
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
            planes.resize_with(channels, Vec::new);
        } else if spec.channels() != &layout || spec.rate() != sample_rate {
            return Err(corrupt(
                "stream changes channel layout or sample rate mid-file",
            ));
        }
        let frames = (planes[0].len() as u64).saturating_add(audio.frames() as u64);
        super::check_pcm_size(frames, channels, max_pcm_bytes)?;
        audio.copy_to_vecs_planar(&mut block);
        for (plane, chunk) in planes.iter_mut().zip(&block) {
            if !chunk.iter().all(|v| v.is_finite()) {
                return Err(corrupt("compressed asset decoded non-finite samples"));
            }
            plane.try_reserve(chunk.len()).map_err(|_| {
                asset_err(
                    codes::BUDGET_EXCEEDED,
                    "insufficient memory for decoded PCM",
                )
            })?;
            plane.extend_from_slice(chunk);
        }
    }
    let frames = planes.first().map_or(0, Vec::len);
    if frames == 0 {
        return Err(corrupt("compressed asset decoded to zero frames"));
    }
    let range = match format_kind {
        #[cfg(feature = "decode-ogg")]
        SampleFormat::Ogg => {
            let total = super::ogg::final_granule(bytes, track_id)
                .ok_or_else(|| corrupt("Ogg audio stream has no complete final page"))?;
            0..frames.min(usize::try_from(total).unwrap_or(usize::MAX))
        }
        #[cfg(feature = "decode-mp4")]
        SampleFormat::M4a | SampleFormat::Mp4 => {
            super::mp4::playable_frames(bytes, track_id, sample_rate, frames)
        }
        _ => 0..frames,
    };
    for plane in &mut planes {
        if range.start != 0 {
            plane.copy_within(range.clone(), 0);
        }
        plane.truncate(range.len());
    }
    let mask = match layout {
        // Symphonia 0.6 maps seven ALAC planes to L R C LFE Cs Ls Rs,
        // but its positioned mask places the rear pair before Cs.
        #[cfg(feature = "decode-mp4")]
        Channels::Positioned(_) if channels == 7 && is_alac => 0x70f,
        Channels::Positioned(positions) => positions.bits(),
        Channels::Discrete(_) => 0,
        _ => return Err(unsupported("unsupported compressed channel layout")),
    };
    Ok((
        DecodedSample {
            channels: planes,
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
        super::layout::Order::Mask(mask),
    ))
}
