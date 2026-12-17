//! Stateful parser context helpers for FLP channel, mixer, FX slot, pattern, and arrangement events.

use oxitone_core::OxitoneError;

use super::arrangement::{decode_marker_ticks, decode_playlist_items, decode_playlist_track_info};
use super::automation::decode_automation_data;
use super::mixer::{apply_insert_flags, decode_insert_routing};
use super::notes::decode_pattern_notes;
use super::raw::{
    RawFlpArrangement, RawFlpChannel, RawFlpFxSlot, RawFlpMarker, RawFlpMixerInsert, RawFlpPattern,
    RawFlpProject,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NameContext {
    None,
    Channel(usize),
    FxSlot { insert: usize, slot_pos: usize },
    MixerInsert(usize),
    PlaylistTrack(usize),
    Arrangement(usize),
}

pub(super) struct FlpParserState {
    pub project: RawFlpProject,
    pub current_channel: Option<usize>,
    pub current_pattern: Option<usize>,
    pub in_mixer_section: bool,
    pub current_insert: usize,
    pub next_fx_slot: usize,
    /// Position inside `mixer_inserts[current_insert].fx_slots` for the active FX slot being parsed.
    pub active_fx_pos: Option<usize>,
    pub current_arrangement: usize,
    pub pending_marker_ticks: Option<u32>,
    pub name_ctx: NameContext,
}

impl FlpParserState {
    pub fn new(ppq: u16) -> Self {
        Self {
            project: RawFlpProject::new(ppq),
            current_channel: None,
            current_pattern: None,
            in_mixer_section: false,
            current_insert: 0,
            next_fx_slot: 0,
            active_fx_pos: None,
            current_arrangement: 0,
            pending_marker_ticks: None,
            name_ctx: NameContext::None,
        }
    }

    fn ensure_insert(&mut self, idx: usize) -> &mut RawFlpMixerInsert {
        self.project
            .mixer_inserts
            .entry(idx)
            .or_insert_with(|| RawFlpMixerInsert::new(idx))
    }

    pub fn cur_channel_mut(&mut self) -> Option<&mut RawFlpChannel> {
        let id = self.current_channel?;
        self.project.channels.get_mut(&id)
    }

    pub fn start_channel(&mut self, id: usize) {
        self.project
            .channels
            .entry(id)
            .or_insert_with(|| RawFlpChannel::new(id));
        self.current_channel = Some(id);
        self.current_pattern = None;
        self.in_mixer_section = false;
        self.active_fx_pos = None;
        self.name_ctx = NameContext::Channel(id);
    }

    pub fn start_pattern(&mut self, id: usize) {
        self.project
            .patterns
            .entry(id)
            .or_insert_with(|| RawFlpPattern::new(id));
        self.current_pattern = Some(id);
    }

    pub fn apply_insert_name(&mut self, name: String) {
        self.in_mixer_section = true;
        if name.is_empty() {
            return;
        }
        let idx = self.current_insert;
        self.ensure_insert(idx).name = Some(name);
        self.name_ctx = NameContext::MixerInsert(idx);
    }

    /// `EV_INSERT_FLAGS` (236) opens a mixer insert's slot section and sets mute/FX-bypass flags.
    pub fn apply_insert_flags(&mut self, data: &[u8]) {
        self.in_mixer_section = true;
        self.next_fx_slot = 0;
        self.active_fx_pos = None;
        let idx = self.current_insert;
        apply_insert_flags(data, self.ensure_insert(idx));
        self.name_ctx = NameContext::MixerInsert(idx);
    }

    /// `EV_FX_SLOT_NUM` (98) terminates an FX slot in FL 12+/20+/25+ and reports its exact 0..=9 index.
    pub fn finish_fx_slot(&mut self, slot: usize) {
        self.in_mixer_section = true;
        if let Some(pos) = self.active_fx_pos.take() {
            let idx = self.current_insert;
            if let Some(fx) = self
                .project
                .mixer_inserts
                .get_mut(&idx)
                .and_then(|bus| bus.fx_slots.get_mut(pos))
            {
                fx.slot_index = slot;
            }
        }
        self.next_fx_slot = slot.saturating_add(1);
    }

    /// `EV_INSERT_ROUTING` (235) records outgoing mixer routes and closes the current insert.
    pub fn apply_insert_routing(&mut self, data: &[u8]) {
        self.in_mixer_section = true;
        let idx = self.current_insert;
        let bus = self.ensure_insert(idx);
        bus.routed_to = decode_insert_routing(data);
        bus.has_explicit_routing = true;
        self.current_insert += 1;
        self.next_fx_slot = 0;
        self.active_fx_pos = None;
        self.name_ctx = NameContext::MixerInsert(self.current_insert);
    }

    pub fn set_plugin_name(&mut self, plugin_name: String) {
        if plugin_name.is_empty() {
            return;
        }
        if self.in_mixer_section {
            let insert_idx = self.current_insert;
            let slot_index = self.next_fx_slot;
            let insert = self.ensure_insert(insert_idx);
            let slot_pos = insert.fx_slots.len();
            insert.fx_slots.push(RawFlpFxSlot {
                slot_index,
                plugin_name,
                display_name: None,
                plugin_state: None,
                mix: 1.0,
                bypass: false,
            });
            // In FL 9 (no `ev 98`), consecutive `ev 201` events advance slot_index automatically.
            self.next_fx_slot = slot_index.saturating_add(1);
            self.active_fx_pos = Some(slot_pos);
            self.name_ctx = NameContext::FxSlot {
                insert: insert_idx,
                slot_pos,
            };
        } else if let Some(ch_id) = self.current_channel {
            if let Some(ch) = self.project.channels.get_mut(&ch_id) {
                ch.plugin_name = Some(plugin_name);
                self.name_ctx = NameContext::Channel(ch_id);
            }
        }
    }

    pub fn apply_plugin_params(&mut self, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        if self.in_mixer_section {
            if let Some(slot_pos) = self.active_fx_pos {
                let idx = self.current_insert;
                if let Some(fx) = self
                    .project
                    .mixer_inserts
                    .get_mut(&idx)
                    .and_then(|bus| bus.fx_slots.get_mut(slot_pos))
                {
                    fx.plugin_state = Some(data.to_vec());
                }
            }
        } else if let Some(ch) = self.cur_channel_mut() {
            ch.plugin_state = Some(data.to_vec());
        }
    }

    pub fn set_display_name(&mut self, label: String) {
        if label.is_empty() {
            return;
        }
        match self.name_ctx {
            NameContext::Channel(id) => {
                if let Some(ch) = self.project.channels.get_mut(&id) {
                    ch.display_name = Some(label);
                }
            }
            NameContext::FxSlot { insert, slot_pos } => {
                if let Some(fx) = self
                    .project
                    .mixer_inserts
                    .get_mut(&insert)
                    .and_then(|bus| bus.fx_slots.get_mut(slot_pos))
                {
                    fx.display_name = Some(label);
                }
            }
            NameContext::MixerInsert(idx) => {
                self.ensure_insert(idx).name = Some(label);
            }
            NameContext::PlaylistTrack(idx) => {
                let arr_idx = self.current_arrangement;
                if let Some(track) = self.ensure_arrangement(arr_idx).tracks.get_mut(&idx) {
                    track.name = Some(label);
                }
            }
            NameContext::Arrangement(idx) => {
                self.ensure_arrangement(idx).name = Some(label);
            }
            NameContext::None => {}
        }
    }

    pub fn apply_pattern_notes(&mut self, data: &[u8]) -> Result<(), OxitoneError> {
        let pat_id = self.current_pattern.unwrap_or(1);
        let pat = self
            .project
            .patterns
            .entry(pat_id)
            .or_insert_with(|| RawFlpPattern::new(pat_id));
        let (notes, stats) = decode_pattern_notes(data)?;
        self.project.slide_note_count += stats.slide_or_porta;
        self.project.per_note_mod_count += stats.per_note_mods;
        pat.notes.extend(notes);
        Ok(())
    }

    pub fn apply_playlist_track(&mut self, data: &[u8]) {
        if let Some(track) = decode_playlist_track_info(data) {
            let idx = track.index;
            let arr_idx = self.current_arrangement;
            let arr = self.ensure_arrangement(arr_idx);
            arr.tracks.entry(idx).or_insert(track);
            self.name_ctx = NameContext::PlaylistTrack(idx);
        }
    }

    pub fn apply_playlist_items(&mut self, data: &[u8]) -> Result<(), OxitoneError> {
        let fl20 = self.project.is_fl20_plus();
        let fl25 = self.project.is_fl25_plus();
        let items = decode_playlist_items(data, fl20, fl25)?;
        let arr_idx = self.current_arrangement;
        let arr = self.ensure_arrangement(arr_idx);
        arr.items.extend(items);
        Ok(())
    }

    pub fn record_marker_time(&mut self, raw: u32) {
        self.pending_marker_ticks = Some(decode_marker_ticks(raw));
    }

    pub fn commit_marker_name(&mut self, name: String) {
        if let Some(ticks) = self.pending_marker_ticks.take() {
            let arr_idx = self.current_arrangement;
            let arr = self.ensure_arrangement(arr_idx);
            arr.markers.push(RawFlpMarker {
                name: if name.is_empty() {
                    "Marker".to_string()
                } else {
                    name
                },
                position_ticks: ticks,
            });
        }
    }

    pub fn apply_automation_data(&mut self, data: &[u8]) {
        if let Some(ch_id) = self.current_channel {
            if let Some(auto_data) = decode_automation_data(data) {
                self.project.automation_clips.insert(ch_id, auto_data);
            }
        }
    }

    pub fn ensure_arrangement(&mut self, index: usize) -> &mut RawFlpArrangement {
        if let Some(pos) = self
            .project
            .arrangements
            .iter()
            .position(|a| a.index == index)
        {
            return &mut self.project.arrangements[pos];
        }
        self.project
            .arrangements
            .push(RawFlpArrangement::new(index));
        self.project.arrangements.last_mut().expect("just pushed")
    }
}
