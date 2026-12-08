//! Raw C ABI v2 POD types mirroring `include/oxitone_plugin.h`.
//!
//! This file is deliberately self-contained (`std` only, no `crate::` imports)
//! so standalone `rustc` C-ABI fixture tests can include it directly.

use std::ffi::{c_char, c_void};

pub const ABI_MAJOR: u32 = 2;
pub const ABI_MINOR: u32 = 0;

pub const OXI_INSTRUMENT: u32 = 0;
pub const OXI_EFFECT: u32 = 1;

pub const OXI_NONE: u32 = 0;
pub const OXI_MONO: u32 = 1;
pub const OXI_STEREO: u32 = 2;

pub const OXI_SIDECHAIN: u32 = 1;
pub const OXI_REPORTS_TAIL: u32 = 2;
pub const OXI_SUPPORTS_STATE: u32 = 4;
pub const OXI_SUPPORTS_RESOURCES: u32 = 8;
pub const OXI_CONFIG_MIGRATE: u32 = 16;
pub const OXI_KNOWN_CAPABILITIES: u32 = OXI_SIDECHAIN
    | OXI_REPORTS_TAIL
    | OXI_SUPPORTS_STATE
    | OXI_SUPPORTS_RESOURCES
    | OXI_CONFIG_MIGRATE;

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

/// Note event kind; velocity is meaningful for both (off-velocity on `NoteOff`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum NoteEventKind {
    NoteOn = OXI_NOTE_ON,
    NoteOff = OXI_NOTE_OFF,
}

/// Resource slot kind declared by a plugin descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ResourceKind {
    SamplePcm = OXI_RESOURCE_SAMPLE_PCM,
    OpaqueBytes = OXI_RESOURCE_OPAQUE_BYTES,
}

/// Explicit realtime reset reason passed to `reset(instance, reason)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ResetReason {
    Flush = OXI_RESET_FLUSH,
    Seek = OXI_RESET_SEEK,
    Loop = OXI_RESET_LOOP,
}

/// Sample-accurate note event inside one block.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct NoteEvent {
    /// Frame offset within the block, `< frames`.
    pub frame_offset: u32,
    pub kind: NoteEventKind,
    pub pitch: u8,
    /// `0..=1` velocity domain.
    pub velocity: f32,
    /// Host-assigned token pairing overlapping same-pitch NoteOn/NoteOff voices (0 = untokened).
    pub event_token: u64,
}

pub type OxiNoteEventV2 = NoteEvent;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OxiParamSpecV2 {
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
pub struct OxiResourceSlotSpecV2 {
    pub id: *const c_char,
    pub kind: u32,
    pub required: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OxiPluginDescriptorV2 {
    pub abi_major: u32,
    pub abi_minor: u32,
    pub struct_size: u32,
    pub plugin_id: *const c_char,
    pub plugin_version: *const c_char,
    pub kind: u32,
    pub input_layout: u32,
    pub output_layout: u32,
    pub capabilities: u32,
    pub params: *const OxiParamSpecV2,
    pub param_count: u32,
    pub resources: *const OxiResourceSlotSpecV2,
    pub resource_count: u32,
    pub state_schema: *const c_char,
    pub max_polyphony: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OxiStateViewV2 {
    pub bytes: *const u8,
    pub len: u64,
    pub schema: *const c_char,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OxiResourceViewV2 {
    pub slot_id: *const c_char,
    pub kind: u32,
    pub channels: u32,
    pub frames: u64,
    pub sample_rate: f64,
    pub pcm_channels: *const *const f32,
    pub bytes: *const u8,
    pub byte_len: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OxiHostContextV2 {
    pub struct_size: u32,
    pub sample_rate: f64,
    pub max_block_size: u32,
    pub state: OxiStateViewV2,
    pub resources: *const OxiResourceViewV2,
    pub resource_count: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OxiParameterEventV2 {
    pub frame_offset: u32,
    pub parameter_index: u32,
    pub value: f64,
}

#[repr(C)]
pub struct OxiProcessContextV2 {
    pub struct_size: u32,
    pub frames: u32,
    pub sample_rate: f64,
    pub inputs: *const *const f32,
    pub input_count: u32,
    pub outputs: *const *mut f32,
    pub output_count: u32,
    pub notes: *const NoteEvent,
    pub note_count: u32,
    pub parameters: *const OxiParameterEventV2,
    pub parameter_count: u32,
    pub sidechain: *const *const f32,
    pub sidechain_count: u32,
}

pub type OxiValidateConfigFn = unsafe extern "C" fn(*const OxiStateViewV2, *mut c_char, u32) -> u32;
pub type OxiMigrateConfigFn =
    unsafe extern "C" fn(*const c_char, *const OxiStateViewV2, *mut u8, u32, *mut u32) -> u32;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OxiPluginEntryV2 {
    pub abi_major: u32,
    pub abi_minor: u32,
    pub struct_size: u32,
    pub descriptor: *const OxiPluginDescriptorV2,
    pub min_host_version: *const c_char,
    pub create: Option<unsafe extern "C" fn(*const OxiHostContextV2) -> *mut c_void>,
    pub dispose: Option<unsafe extern "C" fn(*mut c_void)>,
    pub prepare: Option<unsafe extern "C" fn(*mut c_void, f64, u32) -> u32>,
    pub process: Option<unsafe extern "C" fn(*mut c_void, *const OxiProcessContextV2) -> u32>,
    pub reset: Option<unsafe extern "C" fn(*mut c_void, u32)>,
    pub tail_frames: Option<unsafe extern "C" fn(*const c_void) -> u64>,
    pub latency_frames: Option<unsafe extern "C" fn(*const c_void) -> u64>,
    pub validate_config: Option<OxiValidateConfigFn>,
    pub migrate_config: Option<OxiMigrateConfigFn>,
}
