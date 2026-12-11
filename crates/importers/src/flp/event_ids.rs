//! Clean-room FLP TLV event ID constants and channel type discriminants.
//!
//! Event payloads follow FLP's four fixed ID tiers:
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
pub const EV_DOTS: u8 = 97;
pub const EV_NEW_ARRANGEMENT: u8 = 99;

// --- DWord events (128..=191) ---
pub const EV_TIME_MARKER_TIME: u8 = 148;
pub const EV_FINE_TEMPO: u8 = 156;
pub const EV_TIME_MARKER_NUM: u8 = 158;
pub const EV_TIME_MARKER_DEN: u8 = 159;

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
pub const EV_CHAN_PARAMS: u8 = 216;
pub const EV_BASIC_CHAN_PARAMS: u8 = 219;
pub const EV_AUTOMATION_DATA: u8 = 223;
pub const EV_PATTERN_NOTES: u8 = 224;
pub const EV_AUTOMATION_LINK: u8 = 225;
pub const EV_PLAYLIST_ITEMS: u8 = 233;
pub const EV_AUTOMATION_CHANNELS: u8 = 234;
pub const EV_INSERT_PARAMS: u8 = 235;
pub const EV_INSERT_ROUTING: u8 = 236;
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

// --- Mixer parameter IDs inside `EV_INSERT_PARAMS` (12-byte records) ---
pub const MIXER_PARAM_VOLUME: u32 = 0xC0;
pub const MIXER_PARAM_PAN: u32 = 0xC1;
pub const MIXER_PARAM_STEREO_SEP: u32 = 0xC2;
pub const MIXER_PARAM_FLAGS: u32 = 0xC4;
pub const MIXER_PARAM_SEND_BASE: u32 = 0x4000;

// --- Note flags inside `EV_PATTERN_NOTES` (24-byte records) ---
pub const NOTE_FLAG_SLIDE: u16 = 0x0008;
pub const NOTE_FLAG_PORTA: u16 = 0x0010;
pub const NOTE_FLAG_MUTED: u16 = 0x0020;

// --- Playlist item flags inside `EV_PLAYLIST_ITEMS` ---
pub const PL_ITEM_FLAG_MUTED: u16 = 0x2000;
