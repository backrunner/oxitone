//! HAL nominal-rate capabilities and the adapt-device control transaction.
use super::{address, global, props, status_context, AudioDeviceID, AudioValueRange, OxitoneError};
use coreaudio_sys::{
    kAudioDevicePropertyAvailableNominalSampleRates, kAudioDevicePropertyNominalSampleRate,
    kAudioObjectPropertyScopeGlobal,
};

/// Standard discrete rates used to expand continuous rate ranges for the
/// wire `nominalSampleRates` list.
const STANDARD_RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];

/// Supported nominal sample rates: discrete points plus the standard rates
/// covered by continuous ranges.
pub fn available_nominal_sample_rates(device: AudioDeviceID) -> Vec<u32> {
    let raw = match props::get_vec(
        device,
        &address(
            kAudioDevicePropertyAvailableNominalSampleRates,
            kAudioObjectPropertyScopeGlobal,
        ),
    ) {
        Ok(raw) => raw,
        Err(_) => return Vec::new(),
    };
    let mut rates = Vec::new();
    for chunk in raw
        .as_chunks::<{ std::mem::size_of::<AudioValueRange>() }>()
        .0
    {
        // SAFETY: `chunk` is exactly one AudioValueRange (two f64s, no
        // padding-sensitive fields; the HAL returns a packed array of them).
        let range: AudioValueRange =
            unsafe { std::ptr::read_unaligned(chunk.as_ptr() as *const _) };
        let (min, max) = (range.mMinimum, range.mMaximum);
        if (max - min).abs() < 0.5 {
            rates.push(min.round() as u32);
        } else {
            for &rate in &STANDARD_RATES {
                if f64::from(rate) >= min && f64::from(rate) <= max {
                    rates.push(rate);
                }
            }
        }
    }
    rates.sort_unstable();
    rates.dedup();
    rates
}

/// Whether `rate` is a supported nominal sample rate (discrete point or
/// inside a continuous range).
pub(crate) fn supports_rate(device: AudioDeviceID, rate: f64) -> bool {
    let raw = match props::get_vec(
        device,
        &address(
            kAudioDevicePropertyAvailableNominalSampleRates,
            kAudioObjectPropertyScopeGlobal,
        ),
    ) {
        Ok(raw) => raw,
        Err(_) => return false,
    };
    raw.as_chunks::<{ std::mem::size_of::<AudioValueRange>() }>()
        .0
        .iter()
        .any(|chunk| {
            // SAFETY: same layout argument as `available_nominal_sample_rates`.
            let range: AudioValueRange =
                unsafe { std::ptr::read_unaligned(chunk.as_ptr() as *const _) };
            rate >= range.mMinimum && rate <= range.mMaximum
        })
}

pub(crate) fn nominal_sample_rate(device: AudioDeviceID) -> Result<f64, OxitoneError> {
    props::get::<f64>(device, &global(kAudioDevicePropertyNominalSampleRate))
        .map_err(|s| status_context("failed to read nominal sample rate", s))
}

pub(crate) fn set_nominal_sample_rate(device: AudioDeviceID, rate: f64) -> Result<(), i32> {
    props::set(
        device,
        &global(kAudioDevicePropertyNominalSampleRate),
        &rate,
    )
}
