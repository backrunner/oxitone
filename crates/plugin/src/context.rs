//! Control-thread host/validation contexts and resource views for Plugin ABI 1.0.

use std::ffi::CString;

use crate::abi::{
    OxiHostCallbacksV1, OxiInitialParamV1, OxiResourceViewV1, OxiSampleFramesFn, ResampleTier,
    ResourceKind,
};
use crate::context_parse::parse_resource_view;

/// Prepared resource view borrowed during `Plugin::create`.
#[derive(Debug, Clone)]
pub struct ResourceView<'a> {
    pub slot_id: &'a str,
    pub kind: ResourceKind,
    pub sample_rate: f64,
    pub source_sample_rate: f64,
    pub musical_length_beats: Option<f64>,
    pub loop_points: Option<(u64, u64)>,
    pub pcm: Vec<&'a [f32]>,
    pub bytes: &'a [u8],
}

/// Non-fatal failure returned by `prepare` or `process`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginFault;

/// Host configuration passed to [`crate::Plugin::create`] (control thread).
pub struct HostContext<'a> {
    pub sample_rate: f64,
    pub max_block_size: u32,
    pub resample_quality: ResampleTier,
    pub state_bytes: &'a [u8],
    pub state_schema: Option<&'a str>,
    pub resources: Vec<ResourceView<'a>>,
    pub initial_parameters: &'a [OxiInitialParamV1],
    callbacks: Option<&'a OxiHostCallbacksV1>,
}

impl<'a> HostContext<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        sample_rate: f64,
        max_block_size: u32,
        resample_quality: ResampleTier,
        state_bytes: &'a [u8],
        state_schema: Option<&'a str>,
        resources: Vec<ResourceView<'a>>,
        initial_parameters: &'a [OxiInitialParamV1],
        callbacks: Option<&'a OxiHostCallbacksV1>,
    ) -> Self {
        Self {
            sample_rate,
            max_block_size,
            resample_quality,
            state_bytes,
            state_schema,
            resources,
            initial_parameters,
            callbacks,
        }
    }

    pub fn resource(&self, slot_id: &str) -> Option<&ResourceView<'a>> {
        self.resources.iter().find(|r| r.slot_id == slot_id)
    }

    /// Resolve a project sample by ID via the host's control-thread lease callback.
    pub fn resolve_sample(&self, sample_id: &str) -> Option<ResourceView<'a>> {
        let cb = self.callbacks?;
        let resolve_fn = cb.resolve_sample?;
        let c_id = CString::new(sample_id).ok()?;
        let mut raw = OxiResourceViewV1 {
            slot_id: std::ptr::null(),
            kind: 0,
            channels: 0,
            frames: 0,
            sample_rate: 0.0,
            source_sample_rate: 0.0,
            musical_length_beats: f64::NAN,
            loop_start: 0,
            loop_end: 0,
            pcm_channels: std::ptr::null(),
            bytes: std::ptr::null(),
            byte_len: 0,
        };
        let status = unsafe { resolve_fn(cb.user_data, c_id.as_ptr(), &mut raw) };
        if status != 0 {
            return None;
        }
        unsafe { parse_resource_view(&raw) }
    }

    pub fn beat_to_frame(&self, beat: f64) -> Option<u64> {
        let cb = self.callbacks?;
        let f = cb.beat_to_frame?;
        let mut frame = 0u64;
        let status = unsafe { f(cb.user_data, beat, &mut frame) };
        (status == 0).then_some(frame)
    }

    pub fn bpm_at_frame(&self, frame: u64) -> Option<f64> {
        let cb = self.callbacks?;
        let f = cb.bpm_at_frame?;
        let bpm = unsafe { f(cb.user_data, frame) };
        (bpm.is_finite() && bpm > 0.0).then_some(bpm)
    }

    pub fn tempo_range(&self) -> Option<(f64, f64)> {
        let cb = self.callbacks?;
        let f = cb.tempo_range?;
        let (mut lo, mut hi) = (0.0, 0.0);
        let status = unsafe { f(cb.user_data, &mut lo, &mut hi) };
        (status == 0 && lo.is_finite() && hi.is_finite()).then_some((lo, hi))
    }
}

/// Control-thread validation context passed to [`crate::Plugin::validate_config`].
pub struct ValidateContext<'a> {
    pub has_state: bool,
    pub state_bytes: &'a [u8],
    pub state_schema: Option<&'a str>,
    pub initial_parameters: &'a [OxiInitialParamV1],
    pub resource_bindings: Vec<(&'a str, &'a str)>,
    user_data: *const std::ffi::c_void,
    sample_frames: Option<OxiSampleFramesFn>,
}

impl<'a> ValidateContext<'a> {
    pub(crate) fn new(
        has_state: bool,
        state_bytes: &'a [u8],
        state_schema: Option<&'a str>,
        initial_parameters: &'a [OxiInitialParamV1],
        resource_bindings: Vec<(&'a str, &'a str)>,
        user_data: *const std::ffi::c_void,
        sample_frames: Option<OxiSampleFramesFn>,
    ) -> Self {
        Self {
            has_state,
            state_bytes,
            state_schema,
            initial_parameters,
            resource_bindings,
            user_data,
            sample_frames,
        }
    }

    pub fn sample_frames(&self, sample_id: &str) -> Option<u64> {
        let f = self.sample_frames?;
        let c_id = CString::new(sample_id).ok()?;
        let mut frames = 0u64;
        let status = unsafe { f(self.user_data, c_id.as_ptr(), &mut frames) };
        (status == 0).then_some(frames)
    }
}
