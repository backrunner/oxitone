//! Piano Roll 24-byte note record and Step Sequencer decoding.

use oxitone_core::{codes, OxitoneError};

use super::event_ids::{NOTE_FLAG_MUTED, NOTE_FLAG_PORTA, NOTE_FLAG_SLIDE};
use super::raw::RawFlpNote;

pub const NOTE_RECORD_SIZE: usize = 24;

/// Summary counters returned while decoding a `EV_PATTERN_NOTES` chunk.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoteDecodeStats {
    pub slide_or_porta: usize,
    pub per_note_mods: usize,
}

/// Decode a `EV_PATTERN_NOTES` payload containing packed 24-byte note records.
pub fn decode_pattern_notes(
    bytes: &[u8],
) -> Result<(Vec<RawFlpNote>, NoteDecodeStats), OxitoneError> {
    if bytes.is_empty() {
        return Ok((Vec::new(), NoteDecodeStats::default()));
    }
    if !bytes.len().is_multiple_of(NOTE_RECORD_SIZE) {
        return Err(OxitoneError::new(
            codes::INVALID_PROJECT,
            format!(
                "invalid FLP pattern notes chunk size {}; expected multiple of {NOTE_RECORD_SIZE}",
                bytes.len()
            ),
        ));
    }

    let mut notes = Vec::with_capacity(bytes.len() / NOTE_RECORD_SIZE);
    let mut stats = NoteDecodeStats::default();
    for rec in bytes.chunks_exact(NOTE_RECORD_SIZE) {
        let position_ticks = u32::from_le_bytes([rec[0], rec[1], rec[2], rec[3]]);
        let flags = u16::from_le_bytes([rec[4], rec[5]]);
        let rack = u16::from_le_bytes([rec[6], rec[7]]) as usize;
        let duration_ticks = u32::from_le_bytes([rec[8], rec[9], rec[10], rec[11]]);
        let raw_key = u16::from_le_bytes([rec[12], rec[13]]);
        let fine_pitch = rec[16];
        let release = rec[18];
        let pan = rec[20];
        let velocity = rec[21];
        let mod_x = rec[22];
        let mod_y = rec[23];

        if (flags & NOTE_FLAG_MUTED) != 0 {
            continue;
        }
        if (flags & (NOTE_FLAG_SLIDE | NOTE_FLAG_PORTA)) != 0 {
            stats.slide_or_porta += 1;
            if (flags & NOTE_FLAG_SLIDE) != 0 {
                // FL Slide notes modulate pitch rather than sounding a standalone note.
                continue;
            }
        }
        if fine_pitch != 120 || pan != 64 || mod_x != 128 || mod_y != 128 {
            stats.per_note_mods += 1;
        }
        let key = raw_key.min(127) as u8;
        notes.push(RawFlpNote {
            position_ticks,
            duration_ticks,
            channel_index: rack,
            key,
            velocity: velocity.min(128),
            release: release.min(128),
            flags,
            pan,
            fine_pitch,
            mod_x,
            mod_y,
        });
    }
    Ok((notes, stats))
}

/// Convert legacy step-sequencer dots into standard `RawFlpNote` records (C5 = MIDI 60).
pub fn decode_step_dots(
    step_dots: &[(usize, u16)],
    ppq: u16,
    steps_per_beat: u8,
) -> Vec<RawFlpNote> {
    let spb = u32::from(steps_per_beat.max(1));
    let step_ticks = (u32::from(ppq.max(1)) / spb).max(1);
    step_dots
        .iter()
        .map(|&(channel_index, step)| RawFlpNote {
            position_ticks: u32::from(step) * step_ticks,
            duration_ticks: step_ticks,
            channel_index,
            key: 60,
            velocity: 100,
            release: 64,
            flags: 0,
            pan: 64,
            fine_pitch: 120,
            mod_x: 128,
            mod_y: 128,
        })
        .collect()
}
