use napi_derive::napi;
use oxitone::samples::{
    cache_sample as host_cache_sample, encode_ogg_vorbis as host_encode_ogg_vorbis,
    inspect_sample as host_inspect_sample, CacheSampleRequest, EncodeOggVorbisRequest,
    InspectSampleRequest,
};
use oxitone::{codes, OxitoneError};

#[napi(js_name = "inspectSample")]
pub fn inspect_sample(request_json: String) -> napi::Result<String> {
    super::guarded(|| {
        let request: InspectSampleRequest =
            serde_json::from_str(&request_json).map_err(|error| {
                OxitoneError::new(
                    codes::INVALID_PROJECT,
                    format!("invalid sample inspection request: {error}"),
                )
            })?;
        let info = host_inspect_sample(&request)?;
        serde_json::to_string(&info).map_err(|error| {
            OxitoneError::new(
                codes::REALTIME_FAULT,
                format!("sample info encoding failed: {error}"),
            )
        })
    })
}

#[napi(js_name = "cacheSample")]
pub fn cache_sample(request_json: String) -> napi::Result<String> {
    super::guarded(|| {
        let request: CacheSampleRequest = serde_json::from_str(&request_json).map_err(|error| {
            OxitoneError::new(
                codes::INVALID_PROJECT,
                format!("invalid sample cache request: {error}"),
            )
        })?;
        let info = host_cache_sample(&request)?;
        serde_json::to_string(&info).map_err(|error| {
            OxitoneError::new(
                codes::REALTIME_FAULT,
                format!("cached sample encoding failed: {error}"),
            )
        })
    })
}

#[napi(js_name = "encodeOggVorbis")]
pub fn encode_ogg_vorbis(request_json: String) -> napi::Result<String> {
    super::guarded(|| {
        let request: EncodeOggVorbisRequest =
            serde_json::from_str(&request_json).map_err(|error| {
                OxitoneError::new(
                    codes::INVALID_PROJECT,
                    format!("invalid ogg vorbis export request: {error}"),
                )
            })?;
        let info = host_encode_ogg_vorbis(&request)?;
        serde_json::to_string(&info).map_err(|error| {
            OxitoneError::new(
                codes::REALTIME_FAULT,
                format!("encoded audio info encoding failed: {error}"),
            )
        })
    })
}
