//! Control-thread resource leases and ABI 1.0 instance creation.

use std::collections::BTreeMap;
use std::ffi::{c_char, c_void, CString};
use std::mem::size_of;
use std::sync::Arc;

use oxitone_core::wire::ResampleQuality;
use oxitone_core::OxitoneError;
use oxitone_graph::abi_c::{
    OxiHostCallbacksV1, OxiHostContextV1, OxiResourceViewV1, OxiStateViewV1,
    OXI_MAX_DYNAMIC_RESOURCES, OXI_RESAMPLE_SINC256, OXI_RESAMPLE_SINC512, OXI_RESAMPLE_SINC64,
    OXI_RESOURCE_OPAQUE_BYTES, OXI_RESOURCE_SAMPLE_PCM,
};
use oxitone_graph::{ConfigValidationContext, CreateContext, PreparedResource};
use oxitone_samples::PreparedSample;

use super::callbacks::CreateCallbackBridge;
use super::config::{map_initial_params, run_validate_config};
use super::{fault, LoadedPlugin};

/// Keeps prepared PCM / opaque buffers and raw-owned pointer tables alive until after `dispose`.
pub(super) struct ResourceLease {
    resources: Vec<PreparedResource>,
    slot_ids: Vec<*mut c_char>,
    pcm_tables: Vec<*mut [*const f32; 2]>,
    dynamic_cache: Vec<(String, OxiResourceViewV1)>,
}

// SAFETY: `ResourceLease` owns every raw pointer exclusively and frees them in `Drop`.
unsafe impl Send for ResourceLease {}

impl Drop for ResourceLease {
    fn drop(&mut self) {
        for ptr in self.pcm_tables.drain(..) {
            // SAFETY: allocated by `Box::into_raw` in `push_resource`.
            unsafe { drop(Box::from_raw(ptr)) };
        }
        for ptr in self.slot_ids.drain(..) {
            // SAFETY: allocated by `CString::into_raw` in `push_resource`.
            unsafe { drop(CString::from_raw(ptr)) };
        }
    }
}

impl ResourceLease {
    fn new(capacity: usize) -> Self {
        Self {
            resources: Vec::with_capacity(capacity),
            slot_ids: Vec::with_capacity(capacity),
            pcm_tables: Vec::with_capacity(capacity),
            dynamic_cache: Vec::new(),
        }
    }

    fn push_resource(
        &mut self,
        slot: &str,
        res: PreparedResource,
    ) -> Result<OxiResourceViewV1, OxitoneError> {
        let slot_ptr = CString::new(slot)
            .map_err(|_| OxitoneError::new("PluginConfigInvalid", "resource slot contains NUL"))?
            .into_raw();
        self.slot_ids.push(slot_ptr);
        let view = match &res {
            PreparedResource::SamplePcm(sample) => {
                let chans = sample.channels.len().min(2);
                let mut ptrs = Box::new([std::ptr::null::<f32>(); 2]);
                for (c, channel) in sample.channels.iter().take(chans).enumerate() {
                    ptrs[c] = if channel.is_empty() {
                        std::ptr::null()
                    } else {
                        channel.as_ptr()
                    };
                }
                let table_ptr = Box::into_raw(ptrs);
                self.pcm_tables.push(table_ptr);
                OxiResourceViewV1 {
                    slot_id: slot_ptr.cast_const(),
                    kind: OXI_RESOURCE_SAMPLE_PCM,
                    channels: chans as u32,
                    frames: sample.frames(),
                    sample_rate: f64::from(sample.sample_rate),
                    source_sample_rate: f64::from(sample.metadata.source_sample_rate),
                    musical_length_beats: sample
                        .musical_length_beats
                        .map_or(f64::NAN, |b| b.to_f64()),
                    loop_start: sample.loop_points.map_or(0, |lp| lp.start_frame),
                    loop_end: sample.loop_points.map_or(0, |lp| lp.end_frame),
                    pcm_channels: table_ptr.cast::<*const f32>(),
                    bytes: std::ptr::null(),
                    byte_len: 0,
                }
            }
            PreparedResource::OpaqueBytes(bytes) => OxiResourceViewV1 {
                slot_id: slot_ptr.cast_const(),
                kind: OXI_RESOURCE_OPAQUE_BYTES,
                channels: 0,
                frames: 0,
                sample_rate: 0.0,
                source_sample_rate: 0.0,
                musical_length_beats: f64::NAN,
                loop_start: 0,
                loop_end: 0,
                pcm_channels: std::ptr::null(),
                bytes: if bytes.is_empty() {
                    std::ptr::null()
                } else {
                    bytes.as_ptr()
                },
                byte_len: bytes.len() as u64,
            },
        };
        self.resources.push(res);
        Ok(view)
    }

    pub(super) fn lease_dynamic(
        &mut self,
        sample_id: &str,
        sample: Arc<PreparedSample>,
    ) -> Option<OxiResourceViewV1> {
        if let Some((_, view)) = self.dynamic_cache.iter().find(|(id, _)| id == sample_id) {
            return Some(*view);
        }
        if self.dynamic_cache.len() >= OXI_MAX_DYNAMIC_RESOURCES {
            return None;
        }
        let view = self
            .push_resource(sample_id, PreparedResource::SamplePcm(sample))
            .ok()?;
        self.dynamic_cache.push((sample_id.to_string(), view));
        Some(view)
    }
}

fn resample_tier_code(quality: ResampleQuality) -> u32 {
    match quality {
        ResampleQuality::Sinc64 => OXI_RESAMPLE_SINC64,
        ResampleQuality::Sinc256 => OXI_RESAMPLE_SINC256,
        ResampleQuality::Sinc512 => OXI_RESAMPLE_SINC512,
    }
}

fn source_frame_count(sample: &PreparedSample) -> u64 {
    let dst = sample.sample_rate.max(1);
    let src = sample.metadata.source_sample_rate;
    if src == 0 || src == dst {
        sample.frames()
    } else {
        ((sample.frames() as f64) * f64::from(src) / f64::from(dst)).round() as u64
    }
}

pub(super) fn create_handle(
    shared: &LoadedPlugin,
    ctx: &CreateContext<'_>,
) -> Result<(*mut c_void, ResourceLease), OxitoneError> {
    let descriptor = &shared.descriptor;
    if ctx.state.is_some() && !descriptor.capabilities.supports_state {
        return Err(OxitoneError::new(
            "PluginConfigInvalid",
            "plugin does not accept structured or opaque state",
        ));
    }
    if !ctx.resources.is_empty()
        && !descriptor.capabilities.supports_resources
        && !descriptor.capabilities.dynamic_resources
    {
        return Err(OxitoneError::new(
            "PluginCapabilityUnsupported",
            "plugin does not accept host-prepared resources",
        ));
    }
    let state_bytes: Vec<u8> = match ctx.state {
        Some(value) => serde_json::to_vec(value)
            .map_err(|e| OxitoneError::new("PluginConfigInvalid", e.to_string()))?,
        None => Vec::new(),
    };
    let schema_cstr = descriptor
        .state_schema
        .as_ref()
        .map(|s| CString::new(s.as_str()))
        .transpose()
        .map_err(|_| OxitoneError::new("PluginConfigInvalid", "state schema contains NUL"))?;
    if shared.entry.validate_config.is_some() {
        let bindings: BTreeMap<String, String> = ctx
            .resources
            .keys()
            .map(|k| (k.clone(), k.clone()))
            .collect();
        let sample_frames = |id: &str| -> Option<u64> {
            ctx.callbacks
                .and_then(|cb| cb.resolve_sample(id))
                .map(|s| source_frame_count(&s))
                .or_else(|| match ctx.resources.get(id) {
                    Some(PreparedResource::SamplePcm(s)) => Some(source_frame_count(s)),
                    _ => None,
                })
        };
        let vctx = ConfigValidationContext {
            path: "$.state",
            parameters: ctx.parameters,
            state: ctx.state,
            resources: (!bindings.is_empty()).then_some(&bindings),
            sample_frames: &sample_frames,
        };
        run_validate_config(shared, &vctx)?;
    }
    let mut lease = ResourceLease::new(ctx.resources.len());
    let mut views = Vec::with_capacity(ctx.resources.len());
    for (slot, res) in ctx.resources {
        views.push(lease.push_resource(slot, res.clone())?);
    }
    let initial = map_initial_params(descriptor, ctx.parameters);
    let mut bridge = ctx.callbacks.map(|callbacks| CreateCallbackBridge {
        callbacks,
        lease: &mut lease,
    });
    let raw_callbacks = bridge.as_mut().map(CreateCallbackBridge::raw_callbacks);
    let context = OxiHostContextV1 {
        struct_size: size_of::<OxiHostContextV1>() as u32,
        sample_rate: ctx.host.sample_rate,
        max_block_size: ctx.host.max_block_size,
        resample_quality: resample_tier_code(ctx.resample_quality),
        state: OxiStateViewV1 {
            bytes: if state_bytes.is_empty() {
                std::ptr::null()
            } else {
                state_bytes.as_ptr()
            },
            len: state_bytes.len() as u64,
            schema: schema_cstr
                .as_ref()
                .map_or(std::ptr::null(), |s| s.as_ptr()),
        },
        resources: if views.is_empty() {
            std::ptr::null()
        } else {
            views.as_ptr()
        },
        resource_count: views.len() as u32,
        initial_parameters: if initial.is_empty() {
            std::ptr::null()
        } else {
            initial.as_ptr()
        },
        initial_parameter_count: initial.len() as u32,
        callbacks: raw_callbacks
            .as_ref()
            .map_or(std::ptr::null(), |c| c as *const OxiHostCallbacksV1),
    };
    let handle = unsafe { shared.entry.create.unwrap()(&context) };
    drop(bridge);
    if handle.is_null() {
        return Err(fault("plugin create returned null"));
    }
    Ok((handle, lease))
}
