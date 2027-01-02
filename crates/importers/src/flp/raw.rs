//! Raw parsed FLP data structures prior to IR normalization.

use std::collections::BTreeMap;

use super::stretch::RawFlpStretch;

/// Raw FLP project assembled directly from the `FLhd` + `FLdt` event stream.
#[derive(Debug, Clone)]
pub struct RawFlpProject {
    pub ppq: u16,
    pub version: Option<String>,
    pub version_tuple: Option<(u32, u32)>,
    pub title: Option<String>,
    /// Tempo knob position when the project was saved.
    pub bpm: f64,
    /// Tempo FL resets to when the song starts, if the control was initialized.
    pub initial_bpm: Option<f64>,
    pub bar_steps: Option<u8>,
    pub steps_per_beat: Option<u8>,
    pub time_sig_num: Option<u8>,
    pub time_sig_den: Option<u8>,
    pub channels: BTreeMap<usize, RawFlpChannel>,
    pub patterns: BTreeMap<usize, RawFlpPattern>,
    pub mixer_inserts: BTreeMap<usize, RawFlpMixerInsert>,
    pub arrangements: Vec<RawFlpArrangement>,
    pub automation_clips: BTreeMap<usize, RawFlpAutomationData>,
    pub automation_links: Vec<RawFlpAutomationLink>,
    pub slide_note_count: usize,
    pub per_note_mod_count: usize,
}

impl RawFlpProject {
    pub fn new(ppq: u16) -> Self {
        Self {
            ppq,
            version: None,
            version_tuple: None,
            title: None,
            bpm: 130.0,
            initial_bpm: None,
            bar_steps: None,
            steps_per_beat: None,
            time_sig_num: None,
            time_sig_den: None,
            channels: BTreeMap::new(),
            patterns: BTreeMap::new(),
            mixer_inserts: BTreeMap::new(),
            arrangements: Vec::new(),
            automation_clips: BTreeMap::new(),
            automation_links: Vec::new(),
            slide_note_count: 0,
            per_note_mod_count: 0,
        }
    }

    pub fn uses_utf16(&self) -> bool {
        match self.version_tuple {
            Some((major, minor)) => major > 11 || (major == 11 && minor >= 5),
            None => false,
        }
    }

    pub fn is_fl20_plus(&self) -> bool {
        self.version_tuple.is_some_and(|(major, _)| major >= 20)
    }

    pub fn is_fl25_plus(&self) -> bool {
        self.version_tuple.is_some_and(|(major, _)| major >= 25)
    }
}

#[derive(Debug, Clone)]
pub struct RawFlpChannel {
    pub index: usize,
    pub name: Option<String>,
    pub display_name: Option<String>,
    pub plugin_name: Option<String>,
    pub plugin_state: Option<Vec<u8>>,
    pub chan_type: u8,
    pub sample_path: Option<String>,
    pub enabled: bool,
    /// Raw volume (`0..=12800`, default `10000`).
    pub raw_volume: u32,
    /// Raw pan (`0..=12800`, center `6400`).
    pub raw_pan: u32,
    /// MIN and MAX knobs of an automation clip (`0..=12800` each); they share the event that
    /// carries pan and volume on other channels.
    pub automation_range: Option<(u32, u32)>,
    pub stretch: RawFlpStretch,
    /// Key at which the channel sounds untransposed (default C5, 60).
    pub root_key: u8,
    pub mixer_insert: usize,
    /// Child channel indices for FL Layer channels (`EV_LAYER_CHILD` = 94).
    pub layer_children: Vec<usize>,
}

impl RawFlpChannel {
    pub fn new(index: usize) -> Self {
        Self {
            index,
            name: None,
            display_name: None,
            plugin_name: None,
            plugin_state: None,
            chan_type: 0,
            sample_path: None,
            enabled: true,
            raw_volume: 10_000,
            raw_pan: 6_400,
            automation_range: None,
            stretch: RawFlpStretch::default(),
            root_key: 60,
            mixer_insert: 0,
            layer_children: Vec::new(),
        }
    }

    pub fn resolved_name(&self) -> String {
        self.display_name
            .as_deref()
            .or(self.name.as_deref())
            .or(self.plugin_name.as_deref())
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("Channel {}", self.index + 1))
    }
}

#[derive(Debug, Clone)]
pub struct RawFlpNote {
    pub position_ticks: u32,
    pub duration_ticks: u32,
    pub channel_index: usize,
    pub key: u8,
    pub velocity: u8,
    pub release: u8,
    pub flags: u16,
    pub pan: u8,
    pub fine_pitch: u8,
    pub mod_x: u8,
    pub mod_y: u8,
}

#[derive(Debug, Clone)]
pub struct RawFlpPattern {
    pub index: usize,
    pub name: Option<String>,
    pub notes: Vec<RawFlpNote>,
    /// Legacy step sequencer active steps `(channel_index, step_index)`.
    pub step_dots: Vec<(usize, u16)>,
}

impl RawFlpPattern {
    pub fn new(index: usize) -> Self {
        Self {
            index,
            name: None,
            notes: Vec::new(),
            step_dots: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RawFlpFxSlot {
    pub slot_index: usize,
    pub plugin_name: String,
    pub display_name: Option<String>,
    pub plugin_state: Option<Vec<u8>>,
    pub mix: f64,
    pub bypass: bool,
}

#[derive(Debug, Clone)]
pub struct RawFlpMixerInsert {
    pub index: usize,
    pub name: Option<String>,
    /// Raw FL mixer fader (`0..=16000`, `12800` = 0 dB).
    pub raw_volume: i32,
    /// Raw FL mixer pan (`-6400..=6400`, `0` = center).
    pub raw_pan: i32,
    /// Raw FL stereo separation (`-6400..=6400`, `0` = normal, `6400` = mono, `-6400` = separated).
    pub raw_stereo_sep: i32,
    pub mute: bool,
    pub solo: bool,
    /// True when the insert's master FX bypass switch (`INSERT_FLAG_FX_ENABLED`) is disabled.
    pub fx_bypass_all: bool,
    /// Routed destination insert indices from `EV_INSERT_ROUTING` (235).
    pub routed_to: Vec<usize>,
    /// True once `EV_INSERT_ROUTING` (235) was parsed for this insert (distinguishes unrouted `[]`
    /// from inserts whose routing event was omitted).
    pub has_explicit_routing: bool,
    /// Explicit send levels (`dest_index -> raw_level 0..=16000`; `0` means sidechain).
    pub send_levels: BTreeMap<usize, i32>,
    /// Per-slot initial `(enabled, mix)` parsed from `EV_INIT_EVENTS` (225) before FX slots appear.
    pub fx_slot_inits: BTreeMap<usize, (bool, f64)>,
    pub fx_slots: Vec<RawFlpFxSlot>,
}

impl RawFlpMixerInsert {
    pub fn new(index: usize) -> Self {
        Self {
            index,
            name: None,
            raw_volume: 12_800,
            raw_pan: 0,
            raw_stereo_sep: 0,
            mute: false,
            solo: false,
            fx_bypass_all: false,
            routed_to: Vec::new(),
            has_explicit_routing: false,
            send_levels: BTreeMap::new(),
            fx_slot_inits: BTreeMap::new(),
            fx_slots: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RawFlpPlaylistTrack {
    pub index: usize,
    pub name: Option<String>,
    pub mute: bool,
}

#[derive(Debug, Clone)]
pub struct RawFlpPlaylistItem {
    pub position_ticks: u32,
    pub length_ticks: u32,
    pub track_index: usize,
    pub pattern_base: u16,
    pub item_index: u16,
    /// Set for legacy FL 9 pattern block rows (`pattern_base == 0 && item_index == 0x6000`).
    pub legacy_pattern_index: Option<usize>,
    pub muted: bool,
    /// Trimmed-off start of a pattern clip.
    pub start_offset_ticks: Option<u32>,
    /// Trimmed-off start of a channel clip: beats for automation, milliseconds for audio.
    pub channel_offset: Option<f64>,
    /// Stretch of this clip on top of its channel's; 1 before FL 25.
    pub stretch_factor: f64,
}

#[derive(Debug, Clone)]
pub struct RawFlpMarker {
    pub name: String,
    pub position_ticks: u32,
}

#[derive(Debug, Clone)]
pub struct RawFlpArrangement {
    pub index: usize,
    pub name: Option<String>,
    pub tracks: BTreeMap<usize, RawFlpPlaylistTrack>,
    pub items: Vec<RawFlpPlaylistItem>,
    pub markers: Vec<RawFlpMarker>,
}

impl RawFlpArrangement {
    pub fn new(index: usize) -> Self {
        Self {
            index,
            name: None,
            tracks: BTreeMap::new(),
            items: Vec::new(),
            markers: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RawFlpAutomationPoint {
    pub beat_offset: f64,
    pub value: f64,
    /// Tension and curve mode of the segment that ends at this point.
    pub tension: f32,
    pub mode: u8,
}

#[derive(Debug, Clone)]
pub struct RawFlpAutomationData {
    pub points: Vec<RawFlpAutomationPoint>,
}

#[derive(Debug, Clone)]
pub struct RawFlpAutomationLink {
    pub channel_index: usize,
    pub param_id: u32,
}
