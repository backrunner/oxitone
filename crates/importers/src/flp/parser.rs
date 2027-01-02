//! Stateful TLV stream parser assembling [`RawFlpProject`].

use oxitone_core::OxitoneError;

use super::automation::{decode_automation_links, decode_initial_tempo};
use super::event_ids::*;
use super::mixer::{apply_init_events, reconcile_fx_slot_states};
use super::parser_state::{FlpParserState, NameContext};
use super::raw::RawFlpProject;
use super::reader::{
    decode_ascii_string, decode_events, decode_flp_text, parse_container, parse_fl_version,
    EventValue,
};
use super::stretch::decode_channel_stretch;

/// Parse raw `.flp` bytes into a [`RawFlpProject`].
pub fn parse_flp_bytes(bytes: &[u8]) -> Result<RawFlpProject, OxitoneError> {
    let (header, dt_bytes) = parse_container(bytes)?;
    let events = decode_events(dt_bytes)?;
    let mut state = FlpParserState::new(header.ppq);

    for event in events {
        let utf16 = state.project.uses_utf16();
        match (event.id, event.value) {
            (EV_VERSION, EventValue::Data(data)) => {
                let ver = decode_ascii_string(data);
                state.project.version_tuple = parse_fl_version(&ver);
                if !ver.is_empty() {
                    state.project.version = Some(ver);
                }
            }
            (EV_TITLE, EventValue::Data(data)) => {
                let title = decode_flp_text(data, utf16);
                if !title.is_empty() {
                    state.project.title = Some(title);
                }
            }
            (EV_TEMPO_LEGACY, EventValue::Word(bpm)) if bpm > 0 => {
                state.project.bpm = f64::from(bpm);
            }
            (EV_FINE_TEMPO, EventValue::Dword(raw)) if raw > 0 => {
                state.project.bpm = f64::from(raw) / 1000.0;
            }
            (EV_BAR_LENGTH, EventValue::Byte(v)) => state.project.bar_steps = Some(v),
            (EV_STEPS_PER_BEAT, EventValue::Byte(v)) => state.project.steps_per_beat = Some(v),
            (EV_TIME_SIG_NUM, EventValue::Byte(v)) => state.project.time_sig_num = Some(v),
            (EV_TIME_SIG_DEN, EventValue::Byte(v)) => state.project.time_sig_den = Some(v),

            (EV_NEW_CHAN, EventValue::Word(idx)) => state.start_channel(usize::from(idx)),
            (EV_ENABLED, EventValue::Byte(v)) => {
                if !state.in_mixer_section {
                    if let Some(ch) = state.cur_channel_mut() {
                        ch.enabled = v != 0;
                    }
                }
            }
            (EV_VOL, EventValue::Byte(v)) => {
                if !state.in_mixer_section {
                    if let Some(ch) = state.cur_channel_mut() {
                        ch.raw_volume = u32::from(v) * 100;
                    }
                }
            }
            (EV_PAN, EventValue::Byte(v)) => {
                if !state.in_mixer_section {
                    if let Some(ch) = state.cur_channel_mut() {
                        ch.raw_pan = u32::from(v) * 100;
                    }
                }
            }
            (EV_CHAN_TYPE, EventValue::Byte(kind)) => {
                if let Some(ch) = state.cur_channel_mut() {
                    ch.chan_type = kind;
                }
            }
            (EV_MIX_SLICE_NUM, EventValue::Byte(slice)) => {
                if let Some(ch) = state.cur_channel_mut() {
                    ch.mixer_insert = usize::from(slice);
                }
            }
            (EV_MIX_SLICE_EXT, EventValue::Word(slice)) => {
                if !state.in_mixer_section {
                    if let Some(ch) = state.cur_channel_mut() {
                        ch.mixer_insert = usize::from(slice);
                    }
                }
            }
            (EV_LAYER_CHILD, EventValue::Word(child)) => {
                if !state.in_mixer_section {
                    if let Some(ch) = state.cur_channel_mut() {
                        let idx = usize::from(child);
                        if !ch.layer_children.contains(&idx) {
                            ch.layer_children.push(idx);
                        }
                    }
                }
            }
            (EV_CHAN_NAME, EventValue::Data(data)) => {
                if !state.in_mixer_section {
                    let name = decode_flp_text(data, utf16);
                    if let Some(ch) = state.cur_channel_mut() {
                        if !name.is_empty() {
                            ch.name = Some(name);
                        }
                    }
                }
            }
            (EV_SAMPLE_FILENAME, EventValue::Data(data)) => {
                let path = decode_flp_text(data, utf16);
                if let Some(ch) = state.cur_channel_mut() {
                    if !path.is_empty() {
                        ch.sample_path = Some(path);
                    }
                }
            }
            (EV_BASIC_CHAN_PARAMS, EventValue::Data(data)) if data.len() >= 8 => {
                if let Some(ch) = state.cur_channel_mut() {
                    ch.raw_pan = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
                    ch.raw_volume = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
                    if ch.chan_type == CHAN_TYPE_AUTOMATION {
                        ch.automation_range = Some((ch.raw_pan, ch.raw_volume));
                    }
                }
            }
            (EV_CHAN_SAMPLER_PARAMS, EventValue::Data(data)) => {
                if let Some(ch) = state.cur_channel_mut() {
                    ch.stretch = decode_channel_stretch(data).unwrap_or_default();
                }
            }
            (EV_INIT_CONTROLS, EventValue::Data(data)) if state.current_channel.is_none() => {
                state.project.initial_bpm = decode_initial_tempo(data);
            }
            (EV_CHAN_ROOT_NOTE, EventValue::Dword(note @ 0..=127)) => {
                if let Some(ch) = state.cur_channel_mut() {
                    ch.root_key = note as u8;
                }
            }

            (EV_FX_SLOT_NUM, EventValue::Word(slot)) => state.finish_fx_slot(usize::from(slot)),
            (EV_DEF_PLUGIN_NAME, EventValue::Data(data)) => {
                state.set_plugin_name(decode_flp_text(data, utf16));
            }
            (EV_DISPLAY_NAME, EventValue::Data(data)) => {
                state.set_display_name(decode_flp_text(data, utf16));
            }
            (EV_PLUGIN_PARAMS, EventValue::Data(data)) => state.apply_plugin_params(data),
            (EV_INSERT_NAME, EventValue::Data(data)) => {
                state.apply_insert_name(decode_flp_text(data, utf16));
            }
            (EV_INSERT_FLAGS, EventValue::Data(data)) => state.apply_insert_flags(data),
            (EV_INSERT_ROUTING, EventValue::Data(data)) => state.apply_insert_routing(data),
            (EV_INIT_EVENTS, EventValue::Data(data)) => {
                apply_init_events(data, &mut state.project.mixer_inserts);
            }

            (EV_NEW_PAT, EventValue::Word(pat)) => state.start_pattern(usize::from(pat)),
            (EV_PAT_NAME, EventValue::Data(data)) => {
                let name = decode_flp_text(data, utf16);
                if let Some(pat) = state
                    .current_pattern
                    .and_then(|id| state.project.patterns.get_mut(&id))
                {
                    if !name.is_empty() {
                        pat.name = Some(name);
                    }
                }
            }
            (EV_DOTS, EventValue::Word(step)) => {
                if let (Some(pat_id), Some(ch_id)) = (state.current_pattern, state.current_channel)
                {
                    if let Some(pat) = state.project.patterns.get_mut(&pat_id) {
                        pat.step_dots.push((ch_id, step));
                    }
                }
            }
            (EV_PATTERN_NOTES, EventValue::Data(data)) => state.apply_pattern_notes(data)?,

            (EV_NEW_ARRANGEMENT, EventValue::Word(idx)) => {
                let arr_idx = usize::from(idx);
                state.current_arrangement = arr_idx;
                state.ensure_arrangement(arr_idx);
                state.in_mixer_section = false;
                state.name_ctx = NameContext::Arrangement(arr_idx);
            }
            (EV_ARRANGEMENT_NAME, EventValue::Data(data)) => {
                let name = decode_flp_text(data, utf16);
                let arr_idx = state.current_arrangement;
                let arr = state.ensure_arrangement(arr_idx);
                if !name.is_empty() {
                    arr.name = Some(name);
                }
            }
            (EV_PLAYLIST_TRACK_INFO, EventValue::Data(data)) => state.apply_playlist_track(data),
            (EV_PLAYLIST_TRACK_NAME, EventValue::Data(data)) => {
                if let NameContext::PlaylistTrack(idx) = state.name_ctx {
                    let name = decode_flp_text(data, utf16);
                    let arr_idx = state.current_arrangement;
                    let arr = state.ensure_arrangement(arr_idx);
                    if let Some(track) = arr.tracks.get_mut(&idx) {
                        if !name.is_empty() {
                            track.name = Some(name);
                        }
                    }
                }
            }
            (EV_PLAYLIST_ITEMS, EventValue::Data(data)) => state.apply_playlist_items(data)?,
            (EV_TIME_MARKER_TIME, EventValue::Dword(raw)) => state.record_marker_time(raw),
            (EV_TIME_MARKER_NAME, EventValue::Data(data)) => {
                state.commit_marker_name(decode_flp_text(data, utf16));
            }
            (EV_AUTOMATION_DATA | EV_AUTOMATION_CHANNELS, EventValue::Data(data)) => {
                state.apply_automation_data(data);
            }
            (EV_AUTOMATION_LINK, EventValue::Data(data)) => {
                state
                    .project
                    .automation_links
                    .extend(decode_automation_links(data));
            }
            _ => {}
        }
    }

    reconcile_fx_slot_states(&mut state.project.mixer_inserts);
    Ok(state.project)
}

#[cfg(test)]
#[path = "../../tests/unit/flp_parser.rs"]
mod tests;
