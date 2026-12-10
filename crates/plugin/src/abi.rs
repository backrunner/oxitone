//! Raw C ABI 1.0 POD types mirroring `include/oxitone_plugin.h`.
//!
//! This file is deliberately self-contained (`std` only, no `crate::` imports)
//! so standalone `rustc` C-ABI fixture tests can include it directly.

use std::ffi::{c_char, c_void};

pub const ABI_MAJOR: u32 = 1;
pub const ABI_MINOR: u32 = 0;

pub const OXI_MAX_PARAMS: usize = 4096;
pub const OXI_MAX_STATIC_RESOURCES: usize = 32;
pub const OXI_MAX_DYNAMIC_RESOURCES: usize = 256;

pub const OXI_INSTRUMENT: u32 = 0;
pub const OXI_EFFECT: u32 = 1;

pub const OXI_NONE: u32 = 0;
pub const OXI_MONO: u32 = 1;
pub const OXI_STEREO: u32 = 2;

pub const OXI_SIDECHAIN: u32 = 1 << 0;
pub const OXI_REPORTS_TAIL: u32 = 1 << 1;
pub const OXI_SUPPORTS_STATE: u32 = 1 << 2;
pub const OXI_SUPPORTS_RESOURCES: u32 = 1 << 3;
pub const OXI_CONFIG_MIGRATE: u32 = 1 << 4;
pub const OXI_DYNAMIC_RESOURCES: u32 = 1 << 5;
pub const OXI_AUDIO_PASSTHROUGH: u32 = 1 << 6;
pub const OXI_AUDIO_TAP: u32 = 1 << 7;
pub const OXI_UI_ONLY_PARAMS: u32 = 1 << 8;
pub const OXI_TRANSPORT_AWARE: u32 = 1 << 9;
pub const OXI_MIDI_IN: u32 = 1 << 10;
pub const OXI_MIDI_OUT: u32 = 1 << 11;
pub const OXI_PREFER_ISOLATION: u32 = 1 << 12;
pub const OXI_INITIAL_PARAMS_IN_CREATE: u32 = 1 << 13;

pub const OXI_KNOWN_CAPABILITIES: u32 = OXI_SIDECHAIN
    | OXI_REPORTS_TAIL
    | OXI_SUPPORTS_STATE
    | OXI_SUPPORTS_RESOURCES
    | OXI_CONFIG_MIGRATE
    | OXI_DYNAMIC_RESOURCES
    | OXI_AUDIO_PASSTHROUGH
    | OXI_AUDIO_TAP
    | OXI_UI_ONLY_PARAMS
    | OXI_TRANSPORT_AWARE
    | OXI_MIDI_IN
    | OXI_MIDI_OUT
    | OXI_PREFER_ISOLATION
    | OXI_INITIAL_PARAMS_IN_CREATE;

pub const OXI_NORMALIZED: u32 = 0;
pub const OXI_DB: u32 = 1;
pub const OXI_HZ: u32 = 2;
pub const OXI_SEMITONES: u32 = 3;
pub const OXI_SECONDS: u32 = 4;
pub const OXI_BEATS: u32 = 5;
pub const OXI_ENUM: u32 = 6;

pub const OXI_SMOOTH_NONE: u32 = 0;
pub const OXI_SMOOTH_LINEAR: u32 = 1;
pub const OXI_SMOOTH_ONE_POLE: u32 = 2;

pub const OXI_CONTROL_RATE: u32 = 0;
pub const OXI_AUDIO_RATE: u32 = 1;

pub const OXI_MAP_DEFAULT: u32 = 0;
pub const OXI_MAP_LINEAR: u32 = 1;
pub const OXI_MAP_LOG: u32 = 2;
pub const OXI_MAP_BIPOLAR: u32 = 3;
pub const OXI_MAP_ENUM: u32 = 4;

pub const OXI_NOTE_ON: u32 = 0;
pub const OXI_NOTE_OFF: u32 = 1;

pub const OXI_RESOURCE_SAMPLE_PCM: u32 = 0;
pub const OXI_RESOURCE_OPAQUE_BYTES: u32 = 1;

pub const OXI_RESET_FLUSH: u32 = 0;
pub const OXI_RESET_SEEK: u32 = 1;
pub const OXI_RESET_LOOP: u32 = 2;

pub const OXI_RESAMPLE_SINC64: u32 = 0;
pub const OXI_RESAMPLE_SINC256: u32 = 1;
pub const OXI_RESAMPLE_SINC512: u32 = 2;

pub const OXI_TRANSPORT_VALID: u32 = 1 << 0;
pub const OXI_TRANSPORT_PLAYING: u32 = 1 << 1;
pub const OXI_TRANSPORT_TEMPO_CONSTANT: u32 = 1 << 2;
pub const OXI_TRANSPORT_SEEKED: u32 = 1 << 3;
pub const OXI_TRANSPORT_LOOP_ACTIVE: u32 = 1 << 4;
pub const OXI_TRANSPORT_BEAT_LOCK: u32 = 1 << 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum NoteEventKind {
    NoteOn = OXI_NOTE_ON,
    NoteOff = OXI_NOTE_OFF,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ResourceKind {
    SamplePcm = OXI_RESOURCE_SAMPLE_PCM,
    OpaqueBytes = OXI_RESOURCE_OPAQUE_BYTES,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ResetReason {
    Flush = OXI_RESET_FLUSH,
    Seek = OXI_RESET_SEEK,
    Loop = OXI_RESET_LOOP,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ResampleTier {
    Sinc64 = OXI_RESAMPLE_SINC64,
    Sinc256 = OXI_RESAMPLE_SINC256,
    Sinc512 = OXI_RESAMPLE_SINC512,
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct NoteEvent {
    pub frame_offset: u32,
    pub kind: NoteEventKind,
    pub pitch: u8,
    pub velocity: f32,
    pub event_token: u64,
}

pub type OxiNoteEventV1 = NoteEvent;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OxiParamSpecV1 {
    pub id: *const c_char,
    pub label: *const c_char,
    pub unit: u32,
    pub min: f64,
    pub max: f64,
    pub default_value: f64,
    pub smoothing: u32,
    pub rate: u32,
    pub automation: u8,
    pub mapping: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OxiResourceSlotSpecV1 {
    pub id: *const c_char,
    pub kind: u32,
    pub required: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OxiPluginDescriptorV1 {
    pub abi_major: u32,
    pub abi_minor: u32,
    pub struct_size: u32,
    pub plugin_id: *const c_char,
    pub plugin_version: *const c_char,
    pub kind: u32,
    pub input_layout: u32,
    pub output_layout: u32,
    pub capabilities: u32,
    pub params: *const OxiParamSpecV1,
    pub param_count: u32,
    pub resources: *const OxiResourceSlotSpecV1,
    pub resource_count: u32,
    pub state_schema: *const c_char,
    pub max_polyphony: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OxiStateViewV1 {
    pub bytes: *const u8,
    pub len: u64,
    pub schema: *const c_char,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OxiResourceViewV1 {
    pub slot_id: *const c_char,
    pub kind: u32,
    pub channels: u32,
    pub frames: u64,
    pub sample_rate: f64,
    pub source_sample_rate: f64,
    pub musical_length_beats: f64,
    pub loop_start: u64,
    pub loop_end: u64,
    pub pcm_channels: *const *const f32,
    pub bytes: *const u8,
    pub byte_len: u64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OxiInitialParamV1 {
    pub parameter_index: u32,
    pub value: f64,
}

pub type OxiResolveSampleFn =
    unsafe extern "C" fn(*const c_void, *const c_char, *mut OxiResourceViewV1) -> u32;
pub type OxiBeatToFrameFn = unsafe extern "C" fn(*const c_void, f64, *mut u64) -> u32;
pub type OxiBpmAtFrameFn = unsafe extern "C" fn(*const c_void, u64) -> f64;
pub type OxiTempoRangeFn = unsafe extern "C" fn(*const c_void, *mut f64, *mut f64) -> u32;
pub type OxiSampleFramesFn = unsafe extern "C" fn(*const c_void, *const c_char, *mut u64) -> u32;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OxiHostCallbacksV1 {
    pub struct_size: u32,
    pub user_data: *const c_void,
    pub resolve_sample: Option<OxiResolveSampleFn>,
    pub beat_to_frame: Option<OxiBeatToFrameFn>,
    pub bpm_at_frame: Option<OxiBpmAtFrameFn>,
    pub tempo_range: Option<OxiTempoRangeFn>,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OxiHostContextV1 {
    pub struct_size: u32,
    pub sample_rate: f64,
    pub max_block_size: u32,
    pub resample_quality: u32,
    pub state: OxiStateViewV1,
    pub resources: *const OxiResourceViewV1,
    pub resource_count: u32,
    pub initial_parameters: *const OxiInitialParamV1,
    pub initial_parameter_count: u32,
    pub callbacks: *const OxiHostCallbacksV1,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OxiResourceBindingV1 {
    pub slot_id: *const c_char,
    pub sample_id: *const c_char,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OxiValidateContextV1 {
    pub struct_size: u32,
    pub state: OxiStateViewV1,
    pub has_state: u8,
    pub initial_parameters: *const OxiInitialParamV1,
    pub initial_parameter_count: u32,
    pub resource_bindings: *const OxiResourceBindingV1,
    pub resource_binding_count: u32,
    pub user_data: *const c_void,
    pub sample_frames: Option<OxiSampleFramesFn>,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OxiTransportInfoV1 {
    pub struct_size: u32,
    pub flags: u32,
    pub block_start_frame: u64,
    pub block_start_beat: f64,
    pub block_end_beat: f64,
    pub bpm: f64,
    pub sync_rate_beats: f64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OxiParameterEventV1 {
    pub frame_offset: u32,
    pub parameter_index: u32,
    pub value: f64,
}

#[repr(C)]
pub struct OxiProcessContextV1 {
    pub struct_size: u32,
    pub frames: u32,
    pub sample_rate: f64,
    pub inputs: *const *const f32,
    pub input_count: u32,
    pub outputs: *const *mut f32,
    pub output_count: u32,
    pub notes: *const NoteEvent,
    pub note_count: u32,
    pub parameters: *const OxiParameterEventV1,
    pub parameter_count: u32,
    pub sidechain: *const *const f32,
    pub sidechain_count: u32,
    pub transport: *const OxiTransportInfoV1,
}

pub type OxiValidateConfigFn =
    unsafe extern "C" fn(*const OxiValidateContextV1, *mut c_char, u32) -> u32;
pub type OxiMigrateConfigFn =
    unsafe extern "C" fn(*const c_char, *const OxiStateViewV1, *mut u8, u32, *mut u32) -> u32;
pub type OxiSyncLookaheadFn = unsafe extern "C" fn(*const c_void) -> u64;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OxiPluginEntryV1 {
    pub abi_major: u32,
    pub abi_minor: u32,
    pub struct_size: u32,
    pub descriptor: *const OxiPluginDescriptorV1,
    pub min_host_version: *const c_char,
    pub create: Option<unsafe extern "C" fn(*const OxiHostContextV1) -> *mut c_void>,
    pub dispose: Option<unsafe extern "C" fn(*mut c_void)>,
    pub prepare: Option<unsafe extern "C" fn(*mut c_void, f64, u32) -> u32>,
    pub process: Option<unsafe extern "C" fn(*mut c_void, *const OxiProcessContextV1) -> u32>,
    pub reset: Option<unsafe extern "C" fn(*mut c_void, u32)>,
    pub tail_frames: Option<unsafe extern "C" fn(*const c_void) -> u64>,
    pub latency_frames: Option<unsafe extern "C" fn(*const c_void) -> u64>,
    pub validate_config: Option<OxiValidateConfigFn>,
    pub migrate_config: Option<OxiMigrateConfigFn>,
    pub sync_lookahead_frames: Option<OxiSyncLookaheadFn>,
}
