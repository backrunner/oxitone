//! ADTS AAC framing parser feeding symphonia's AAC-LC codec.
//! Symphonia 0.5 ships `symphonia-codec-aac` without a standalone ADTS demuxer;
//! this module splits self-describing ADTS frames and passes their raw AAC
//! payloads through the same `symphonia` decoder used for MP4/M4A.

use oxitone_core::error::codes;
use oxitone_core::wire::SampleFormat;
use oxitone_core::OxitoneError;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CodecParameters, DecoderOptions, CODEC_TYPE_AAC};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::Packet;

use crate::decode::{asset_err, deinterleave, unsupported};
use crate::types::{ChannelLayoutAction, DecodedSample, SampleMetadata};

const ADTS_SAMPLE_RATES: [u32; 13] = [
    96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 24_000, 22_050, 16_000, 12_000, 11_025, 8_000,
    7_350,
];

struct AdtsHeader {
    profile: u8,
    sr_idx: u8,
    sample_rate: u32,
    ch_cfg: u8,
    header_len: usize,
    frame_len: usize,
}

fn parse_adts_header(buf: &[u8]) -> Option<AdtsHeader> {
    if buf.len() < 7 || buf[0] != 0xff || (buf[1] & 0xf6) != 0xf0 {
        return None;
    }
    let protection_absent = buf[1] & 0x01;
    let profile = (buf[2] >> 6) & 0x03;
    let sr_idx = (buf[2] >> 2) & 0x0f;
    let &sample_rate = ADTS_SAMPLE_RATES.get(sr_idx as usize)?;
    let ch_cfg = ((buf[2] & 0x01) << 2) | ((buf[3] >> 6) & 0x03);
    if ch_cfg == 0 || ch_cfg > 7 {
        return None;
    }
    let frame_len = (((buf[3] as usize) & 0x03) << 11)
        | ((buf[4] as usize) << 3)
        | (((buf[5] as usize) >> 5) & 0x07);
    let header_len = if protection_absent == 1 { 7 } else { 9 };
    if frame_len <= header_len || frame_len > buf.len() {
        return None;
    }
    Some(AdtsHeader {
        profile,
        sr_idx,
        sample_rate,
        ch_cfg,
        header_len,
        frame_len,
    })
}

pub(crate) fn decode_adts(
    bytes: &[u8],
    symphonia_version: &str,
) -> Result<DecodedSample, OxitoneError> {
    let first = parse_adts_header(bytes)
        .ok_or_else(|| unsupported("unrecognized or truncated ADTS AAC stream"))?;
    let aot = first.profile + 1;
    let asc = [
        (aot << 3) | (first.sr_idx >> 1),
        ((first.sr_idx & 1) << 7) | (first.ch_cfg << 3),
    ];
    let mut params = CodecParameters::new();
    params
        .for_codec(CODEC_TYPE_AAC)
        .with_sample_rate(first.sample_rate)
        .with_extra_data(Box::from(asc));
    let mut decoder = symphonia::default::get_codecs()
        .make(&params, &DecoderOptions::default())
        .map_err(|e| unsupported(format!("unsupported ADTS AAC codec: {e}")))?;

    let mut interleaved: Vec<f32> = Vec::new();
    let mut channels = 0usize;
    let mut sample_rate = 0u32;
    let mut pos = 0usize;
    let mut ts = 0u64;
    while pos < bytes.len() {
        let Some(hdr) = parse_adts_header(&bytes[pos..]) else {
            return Err(asset_err(
                codes::ASSET_UNAVAILABLE,
                format!("corrupt or truncated ADTS frame at byte offset {pos}"),
            ));
        };
        let payload = &bytes[pos + hdr.header_len..pos + hdr.frame_len];
        pos += hdr.frame_len;
        let packet = Packet::new_from_slice(0, ts, 1024, payload);
        ts += 1024;
        let audio = match decoder.decode(&packet) {
            Ok(audio) => audio,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(e) => {
                return Err(asset_err(
                    codes::ASSET_UNAVAILABLE,
                    format!("ADTS AAC decode failed: {e}"),
                ))
            }
        };
        let spec = *audio.spec();
        if channels == 0 {
            channels = spec.channels.count();
            sample_rate = spec.rate;
        } else if spec.channels.count() != channels || spec.rate != sample_rate {
            return Err(asset_err(
                codes::ASSET_UNAVAILABLE,
                "ADTS stream changes channel count or sample rate mid-file",
            ));
        }
        let mut buffer = SampleBuffer::<f32>::new(audio.capacity() as u64, spec);
        buffer.copy_interleaved_ref(audio);
        interleaved.extend_from_slice(buffer.samples());
    }
    if channels == 0 {
        return Err(asset_err(
            codes::ASSET_UNAVAILABLE,
            "ADTS AAC asset decoded to zero frames",
        ));
    }
    if !interleaved.iter().all(|v| v.is_finite()) {
        return Err(asset_err(
            codes::ASSET_UNAVAILABLE,
            "ADTS AAC asset decoded non-finite samples",
        ));
    }
    Ok(DecodedSample {
        channels: deinterleave(&interleaved, channels),
        sample_rate,
        loop_points: None,
        metadata: SampleMetadata {
            sha256: String::new(),
            format: SampleFormat::Aac,
            source_sample_rate: sample_rate,
            source_channels: channels as u8,
            source_bit_depth: None,
            channel_layout_action: ChannelLayoutAction::Kept,
            decoder: Some(format!("symphonia {symphonia_version}/aac")),
        },
    })
}
