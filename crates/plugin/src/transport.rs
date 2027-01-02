//! Transport and tempo view for one processing block.

use std::mem::size_of;

use crate::abi::{
    OxiTransportInfoV1, OXI_TRANSPORT_BEAT_LOCK, OXI_TRANSPORT_LOOP_ACTIVE, OXI_TRANSPORT_PLAYING,
    OXI_TRANSPORT_SEEKED, OXI_TRANSPORT_TEMPO_CONSTANT, OXI_TRANSPORT_VALID,
};

/// Realtime-safe transport and tempo context supplied per block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransportInfo {
    pub block_start_frame: u64,
    pub block_start_beat: f64,
    pub block_end_beat: f64,
    pub bpm: f64,
    pub is_playing: bool,
    pub tempo_is_constant: bool,
    pub seeked: bool,
    pub loop_active: bool,
    pub beat_lock: bool,
    pub sync_rate_beats: f64,
}

impl TransportInfo {
    pub fn from_raw(raw: &OxiTransportInfoV1) -> Option<Self> {
        if (raw.struct_size as usize) < size_of::<OxiTransportInfoV1>()
            || (raw.flags & OXI_TRANSPORT_VALID) == 0
            || !raw.bpm.is_finite()
            || raw.bpm <= 0.0
        {
            return None;
        }
        Some(Self {
            block_start_frame: raw.block_start_frame,
            block_start_beat: raw.block_start_beat,
            block_end_beat: raw.block_end_beat,
            bpm: raw.bpm,
            is_playing: (raw.flags & OXI_TRANSPORT_PLAYING) != 0,
            tempo_is_constant: (raw.flags & OXI_TRANSPORT_TEMPO_CONSTANT) != 0,
            seeked: (raw.flags & OXI_TRANSPORT_SEEKED) != 0,
            loop_active: (raw.flags & OXI_TRANSPORT_LOOP_ACTIVE) != 0,
            beat_lock: (raw.flags & OXI_TRANSPORT_BEAT_LOCK) != 0,
            sync_rate_beats: raw.sync_rate_beats,
        })
    }

    pub fn to_raw(self) -> OxiTransportInfoV1 {
        let mut flags = OXI_TRANSPORT_VALID;
        if self.is_playing {
            flags |= OXI_TRANSPORT_PLAYING;
        }
        if self.tempo_is_constant {
            flags |= OXI_TRANSPORT_TEMPO_CONSTANT;
        }
        if self.seeked {
            flags |= OXI_TRANSPORT_SEEKED;
        }
        if self.loop_active {
            flags |= OXI_TRANSPORT_LOOP_ACTIVE;
        }
        if self.beat_lock {
            flags |= OXI_TRANSPORT_BEAT_LOCK;
        }
        OxiTransportInfoV1 {
            struct_size: size_of::<OxiTransportInfoV1>() as u32,
            flags,
            block_start_frame: self.block_start_frame,
            block_start_beat: self.block_start_beat,
            block_end_beat: self.block_end_beat,
            bpm: self.bpm,
            sync_rate_beats: self.sync_rate_beats,
        }
    }

    /// Convenience tuple `(start_beat, end_beat, sync_rate_beats)` when beat-locked sync is active.
    pub fn beat_lock_window(&self) -> Option<(f64, f64, f64)> {
        (self.beat_lock && self.sync_rate_beats > 0.0).then_some((
            self.block_start_beat,
            self.block_end_beat,
            self.sync_rate_beats,
        ))
    }

    /// Mean tempo over the block. `bpm` holds only the tempo at its first frame, so content
    /// that advances in beats needs this to stay on the grid while tempo changes.
    pub fn mean_bpm(&self, frames: usize, sample_rate: f64) -> f64 {
        let span = self.block_end_beat - self.block_start_beat;
        if !self.tempo_is_constant && frames > 0 && span.is_finite() && span > 0.0 {
            span * 60.0 * sample_rate / frames as f64
        } else {
            self.bpm
        }
    }
}
