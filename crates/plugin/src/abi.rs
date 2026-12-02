//! Raw C ABI v1 POD types mirroring `include/oxitone_plugin.h`.
//!
//! This file is deliberately self-contained (`std` only, no `crate::` imports)
//! so standalone `rustc` C-ABI fixture tests can include it directly.

use std::ffi::{c_char, c_void};

pub const ABI_MAJOR: u32 = 1;
pub const ABI_MINOR: u32 = 0;

pub const OXI_INSTRUMENT: u32 = 0;
pub const OXI_EFFECT: u32 = 1;

pub const OXI_NONE: u32 = 0;
pub const OXI_MONO: u32 = 1;
pub const OXI_STEREO: u32 = 2;

pub const OXI_SIDECHAIN: u32 = 1;
pub const OXI_REPORTS_TAIL: u32 = 2;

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

/// Note event kind; velocity is meaningful for both (off-velocity on `NoteOff`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum NoteEventKind {
    NoteOn = OXI_NOTE_ON,
    NoteOff = OXI_NOTE_OFF,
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
pub struct OxiPluginDescriptorV1 {
    pub abi_major: u32,
    pub abi_minor: u32,
    pub plugin_id: *const c_char,
    pub plugin_version: *const c_char,
    pub kind: u32,
    pub input_layout: u32,
    pub output_layout: u32,
    pub capabilities: u32,
    pub params: *const OxiParamSpecV1,
    pub param_count: u32,
    pub max_polyphony: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OxiHostContextV1 {
    pub sample_rate: f64,
    pub max_block_size: u32,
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
}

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
    pub reset: Option<unsafe extern "C" fn(*mut c_void)>,
    pub tail_frames: Option<unsafe extern "C" fn(*const c_void) -> u64>,
    pub latency_frames: Option<unsafe extern "C" fn(*const c_void) -> u64>,
}
