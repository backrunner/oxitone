//! Stateful parser context helpers for FLP channel, mixer, pattern, and arrangement events.

use oxitone_core::OxitoneError;

use super::arrangement::{decode_marker_ticks, decode_playlist_items, decode_playlist_track_info};
use super::automation::{decode_automation_data, decode_automation_links};
use super::mixer::{apply_insert_params, decode_insert_routing};
use super::notes::decode_pattern_notes;
use super::raw::{
    RawFlpArrangement, RawFlpChannel, RawFlpFxSlot, RawFlpMarker, RawFlpMixerInsert, RawFlpPattern,
    RawFlpProject,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NameContext {
    None,
    Channel(usize),
    FxSlot { insert: usize, slot: usize },
    MixerInsert(usize),
    PlaylistTrack(usize),
    Arrangement(usize),
}

pub(super) struct FlpParserState {
    pub project: RawFlpProject,
    pub current_channel: Option<usize>,
    pub current_pattern: Option<usize>,
    pub current_insert: usize,
    pub current_fx_slot: Option<usize>,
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
            current_insert: 0,
            current_fx_slot: None,
            current_arrangement: 0,
            pending_marker_ticks: None,
            name_ctx: NameContext::None,
        }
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
        self.current_fx_slot = None;
        self.name_ctx = NameContext::Channel(id);
    }

    pub fn start_pattern(&mut self, id: usize) {
        self.project
            .patterns
            .entry(id)
            .or_insert_with(|| RawFlpPattern::new(id));
        self.current_pattern = Some(id);
    }

    pub fn set_plugin_name(&mut self, plugin_name: String) {
        if plugin_name.is_empty() {
            return;
        }
        if let Some(slot) = self.current_fx_slot {
            let insert_idx = self.current_insert;
            let insert = self
                .project
                .mixer_inserts
                .entry(insert_idx)
                .or_insert_with(|| RawFlpMixerInsert::new(insert_idx));
            insert.fx_slots.push(RawFlpFxSlot {
                slot_index: slot,
                plugin_name,
                display_name: None,
                mix: 1.0,
                bypass: false,
            });
            self.name_ctx = NameContext::FxSlot {
                insert: insert_idx,
                slot,
            };
        } else if let Some(ch_id) = self.current_channel {
            if let Some(ch) = self.project.channels.get_mut(&ch_id) {
                ch.plugin_name = Some(plugin_name);
                self.name_ctx = NameContext::Channel(ch_id);
            }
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
            NameContext::FxSlot { insert, slot } => {
                if let Some(bus) = self.project.mixer_inserts.get_mut(&insert) {
                    if let Some(fx) = bus.fx_slots.iter_mut().rev().find(|s| s.slot_index == slot) {
                        fx.display_name = Some(label);
                    }
                }
            }
            NameContext::MixerInsert(idx) => {
                let bus = self
                    .project
                    .mixer_inserts
                    .entry(idx)
                    .or_insert_with(|| RawFlpMixerInsert::new(idx));
                bus.name = Some(label);
            }
            NameContext::PlaylistTrack(idx) => {
                let arr_idx = self.current_arrangement;
                let arr = self.ensure_arrangement(arr_idx);
                if let Some(track) = arr.tracks.get_mut(&idx) {
                    track.name = Some(label);
                }
            }
            NameContext::Arrangement(idx) => {
                let arr = self.ensure_arrangement(idx);
                arr.name = Some(label);
            }
            NameContext::None => {}
        }
    }

    pub fn apply_insert_routing(&mut self, data: &[u8]) {
        let idx = self.current_insert;
        let bus = self
            .project
            .mixer_inserts
            .entry(idx)
            .or_insert_with(|| RawFlpMixerInsert::new(idx));
        bus.routed_to = decode_insert_routing(data);
        self.name_ctx = NameContext::MixerInsert(idx);
        self.current_insert += 1;
        self.current_fx_slot = None;
    }

    pub fn apply_insert_params(&mut self, data: &[u8]) {
        apply_insert_params(data, &mut self.project.mixer_inserts);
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
        let items = decode_playlist_items(data, fl20)?;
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

    pub fn apply_automation_links(&mut self, data: &[u8]) {
        self.project
            .automation_links
            .extend(decode_automation_links(data));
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
