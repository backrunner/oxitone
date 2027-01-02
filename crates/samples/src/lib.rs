//! oxitone-samples — sample asset decoding, non-destructive edit baking,
//! sample-rate conversion, and prepared-sample caching. Everything in this
//! crate runs on the control thread during import/prepare
//! (`.agents/docs/02-domain-spec.md` §Sample, `06-format-and-export.md`
//! §Sample 导入策略); nothing here is reachable from the audio callback.
//!
//! Pipeline: [`decode_asset`] verifies the content hash and decodes bytes to
//! non-interleaved `f32` (WAV/AIFF natively, FLAC via rusty_flac,
//! MP3/MP4/M4A/AAC/Ogg Vorbis via Symphonia),
//! [`prepare`] bakes the [`SampleEditSpec`](oxitone_core::wire::SampleEditSpec)
//! (trim, level, normalize, fades) and converts to the engine sample rate,
//! and [`SampleCache`] memoizes prepared segments by
//! source, musical length, edits, target rate and quality.

pub mod cache;
mod cache_file;
mod cache_wav;
mod decode;
mod edit;
#[cfg(feature = "ogg-encode")]
mod encode;
mod import;
mod inspect;
mod preprocess;
pub mod resample;
mod types;
#[cfg(feature = "ogg-encode")]
mod vorbis;
#[cfg(feature = "ogg-encode")]
pub use encode::encode_ogg_vorbis;
pub use import::{cache_sample, cache_transposed_sample};
pub use inspect::{inspect_sample, read_sample, sample_info};
#[cfg(feature = "ogg-encode")]
pub use vorbis::VorbisWriter;

#[cfg(test)]
#[path = "../tests/unit/fixtures.rs"]
mod fixtures;

pub use cache::{prepare_cached, prepare_cached_with_quality, CacheKey, SampleCache};
pub use decode::{
    decode_asset, decode_bytes, decode_bytes_with_limit, decode_pcm_bytes, load_asset, sha256_hex,
    PcmWavReader,
};
pub use edit::{prepare, prepare_with_quality};
pub use types::{ChannelLayoutAction, DecodedSample, LoopPoints, PreparedSample, SampleMetadata};

/// Stable error code for assets whose container, codec, bit depth, or channel
/// configuration the importer cannot represent (`channels: 1|2` contract in
/// `04-api-contracts.md`). Reported with the asset URI as `path`.
pub use oxitone_core::error::codes::SAMPLE_FORMAT_UNSUPPORTED;
