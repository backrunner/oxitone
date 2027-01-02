//! Clean-room FLP TLV event ID constants and channel/mixer discriminants.
//!
//! Event payloads follow FLP's four fixed ID tiers (with the FL 25+ `EV_FL25_META` 3-byte exception):
//! - `0..=63`   -> 1-byte unsigned integer (`u8`)
//! - `64..=127` -> 2-byte little-endian integer (`u16`)
//! - `128..=191`-> 4-byte little-endian integer (`u32`)
//! - `192..=255`-> LEB128 varint byte length followed by variable-length payload

pub const FLHD_MAGIC: &[u8; 4] = b"FLhd";
pub const FLDT_MAGIC: &[u8; 4] = b"FLdt";

// --- Byte events (0..=63) ---
pub const EV_ENABLED: u8 = 0;
pub const EV_VOL: u8 = 2;
pub const EV_PAN: u8 = 3;
pub const EV_BAR_LENGTH: u8 = 17;
pub const EV_STEPS_PER_BEAT: u8 = 18;
pub const EV_CHAN_TYPE: u8 = 21;
pub const EV_MIX_SLICE_NUM: u8 = 22;
pub const EV_TIME_SIG_NUM: u8 = 33;
pub const EV_TIME_SIG_DEN: u8 = 34;

// --- Word events (64..=127) ---
pub const EV_NEW_CHAN: u8 = 64;
pub const EV_NEW_PAT: u8 = 65;
pub const EV_TEMPO_LEGACY: u8 = 66;
pub const EV_CURRENT_SLOT_NUM: u8 = 80;
pub const EV_LAYER_CHILD: u8 = 94;
/// Legacy FL 1..11 step-sequencer dot toggle (FL 12+ writes step dots into `EV_PATTERN_NOTES`).
pub const EV_DOTS: u8 = 92;
pub const EV_FX_SLOT_NUM: u8 = 98;
pub const EV_NEW_ARRANGEMENT: u8 = 99;
pub const EV_MIX_SLICE_EXT: u8 = 104;

// --- DWord events (128..=191) ---
/// Key at which a channel sounds untransposed, written when it is not C5 (60).
pub const EV_CHAN_ROOT_NOTE: u8 = 135;
pub const EV_TIME_MARKER_TIME: u8 = 148;
pub const EV_FINE_TEMPO: u8 = 156;
pub const EV_TIME_MARKER_NUM: u8 = 158;
pub const EV_TIME_MARKER_DEN: u8 = 159;
/// FL Studio 25+ event 172 (`0xAC`) changed from a 4-byte DWord to a 1-byte payload.
pub const EV_FL25_META: u8 = 172;

// --- Variable-length / Text events (192..=255) ---
pub const EV_CHAN_NAME: u8 = 192;
pub const EV_PAT_NAME: u8 = 193;
pub const EV_TITLE: u8 = 194;
pub const EV_SAMPLE_FILENAME: u8 = 196;
pub const EV_VERSION: u8 = 199;
pub const EV_DEF_PLUGIN_NAME: u8 = 201;
pub const EV_DISPLAY_NAME: u8 = 203;
pub const EV_INSERT_NAME: u8 = 204;
pub const EV_TIME_MARKER_NAME: u8 = 205;
pub const EV_NEW_PLUGIN: u8 = 212;
pub const EV_PLUGIN_PARAMS: u8 = 213;
/// Sampler settings of a channel, including its time stretching.
pub const EV_CHAN_SAMPLER_PARAMS: u8 = 215;
/// Initial values of automated controls, written once before the first channel.
pub const EV_INIT_CONTROLS: u8 = 216;
pub const EV_BASIC_CHAN_PARAMS: u8 = 219;
pub const EV_AUTOMATION_DATA: u8 = 223;
pub const EV_PATTERN_NOTES: u8 = 224;
/// Packed 12-byte project/mixer/FX initial parameter records (`(pos: u32, param_id: u32, val: i32)`).
pub const EV_INIT_EVENTS: u8 = 225;
/// 20-byte remote-control / automation clip link records.
pub const EV_AUTOMATION_LINK: u8 = 227;
pub const EV_PLAYLIST_ITEMS: u8 = 233;
pub const EV_AUTOMATION_CHANNELS: u8 = 234;
/// Per-insert routing byte matrix (`bytes[dest] != 0` routes current insert to `dest`).
pub const EV_INSERT_ROUTING: u8 = 235;
/// Per-insert metadata & flags struct (5B in FL 9, 12B `[latency_f32, flags, in_latency_f32]` in FL 12+).
pub const EV_INSERT_FLAGS: u8 = 236;
pub const EV_PLAYLIST_TRACK_INFO: u8 = 238;
pub const EV_PLAYLIST_TRACK_NAME: u8 = 239;
pub const EV_ARRANGEMENT_NAME: u8 = 241;

// --- Channel type codes (`EV_CHAN_TYPE`) ---
pub const CHAN_TYPE_SAMPLER: u8 = 0;
pub const CHAN_TYPE_HYBRID: u8 = 1;
pub const CHAN_TYPE_GENERATOR: u8 = 2;
pub const CHAN_TYPE_LAYER: u8 = 3;
pub const CHAN_TYPE_AUDIO_CLIP: u8 = 4;
pub const CHAN_TYPE_AUTOMATION: u8 = 5;

// --- Packed parameter ID spaces in `EV_INIT_EVENTS` (225) and `EV_AUTOMATION_LINK` (227) ---
/// Mixer insert base in `hi = (param_id >> 16)` for FL 9..24 (`insert = (hi - base) >> 6`, `slot = hi & 0x3F`).
pub const MIXER_HI_BASE_FL20: u16 = 0x2000;
pub const MIXER_HI_END_FL20: u16 = 0x4000;
/// Mixer insert base in `hi = (param_id >> 16)` for FL 25+ dynamic mixer tracks.
pub const MIXER_HI_BASE_FL25: u16 = 0x7000;
/// Global project control space (`hi == 0x4000`).
pub const GLOBAL_HI_BASE: u16 = 0x4000;

pub const GLOBAL_LO_MASTER_VOL: u16 = 0x0000;
pub const GLOBAL_LO_MASTER_PITCH: u16 = 0x0002;
pub const GLOBAL_LO_TEMPO: u16 = 0x0005;

pub const MIXER_LO_FX_ENABLED: u16 = 0x1F00;
pub const MIXER_LO_FX_MIX: u16 = 0x1F01;
pub const MIXER_LO_SEND_BASE: u16 = 0x1F40;
pub const MIXER_LO_SEND_END: u16 = 0x1FC0;
/// Send levels moved here in FL 25 (`base + destination insert`).
pub const MIXER_LO_SEND_BASE_FL25: u16 = 0x2000;
pub const MIXER_LO_SEND_END_FL25: u16 = 0x2200;
pub const MIXER_LO_VOLUME: u16 = 0x1FC0;
pub const MIXER_LO_PAN: u16 = 0x1FC1;
pub const MIXER_LO_STEREO_SEP: u16 = 0x1FC2;

/// Bits inside `EV_INSERT_FLAGS` (`flags: u32` at offset 4 of 12-byte struct).
pub const INSERT_FLAG_POLARITY_INVERT: u32 = 0x0001;
pub const INSERT_FLAG_SWAP_LR: u32 = 0x0002;
pub const INSERT_FLAG_FX_ENABLED: u32 = 0x0004;
pub const INSERT_FLAG_ENABLED: u32 = 0x0008;

// --- Note flags inside `EV_PATTERN_NOTES` (24-byte records) ---
pub const NOTE_FLAG_SLIDE: u16 = 0x0008;
pub const NOTE_FLAG_PORTA: u16 = 0x0010;
pub const NOTE_FLAG_MUTED: u16 = 0x0020;

// --- Playlist item flags inside `EV_PLAYLIST_ITEMS` ---
pub const PL_ITEM_FLAG_MUTED: u16 = 0x2000;
/// Legacy FL 9 pattern block marker in `EV_PLAYLIST_ITEMS` (`pattern_base == 0 && item_index == 0x6000`).
pub const PL_LEGACY_BLOCK_ITEM_INDEX: u16 = 0x6000;
