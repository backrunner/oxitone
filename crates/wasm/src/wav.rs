//! Memory-only offline rendering, independent of live playback and its cursor.
use crate::engine::{invalid, Engine};
use oxitone_core::pcg32::{hash64, Hash64Part};
use oxitone_core::OxitoneError;
use oxitone_render::wav::{WavBitDepth, WavWriter};
use serde_json::{json, Value};
use std::io::Cursor;
use std::path::Path;

/// Room for the header of every supported depth.
const WAV_HEADER_RESERVE: u64 = 128;

impl Engine {
    pub(crate) fn wav(
        &mut self,
        frames: u32,
        start: u64,
        bits: u8,
        dither: bool,
    ) -> Result<Value, OxitoneError> {
        let depth = match bits {
            16 => WavBitDepth::Pcm16,
            24 => WavBitDepth::Pcm24,
            32 => WavBitDepth::Float32,
            _ => return Err(invalid("bitDepth must be 16, 24 or 32")),
        };
        if frames == 0 || u64::from(frames) * 2 * depth.bytes_per_sample() > 256 * 1024 * 1024 {
            return Err(invalid(
                "Wasm WAV export must contain 1 frame through 256 MiB of PCM",
            ));
        }
        start
            .checked_add(u64::from(frames))
            .ok_or_else(|| invalid("render frame overflow"))?;
        // Release the previous file before constructing even the offline
        // graph. Its sample preparation can also require significant memory.
        self.binary = Vec::new();
        let snapshot = self
            .snapshot
            .as_ref()
            .ok_or_else(|| invalid("compile a project first"))?;
        let mut graph = self.build(snapshot, frames as f64 / snapshot.sample_rate as f64)?;
        for event in &self.parameter_events {
            graph.enqueue_parameter(event)?;
        }
        let dither_seed = dither.then(|| {
            hash64(&[
                Hash64Part::Int(snapshot.seed),
                Hash64Part::Str("oxitone.render.dither".into()),
                Hash64Part::Int(0),
            ])
        });
        // Reserve the whole file. Growing by doubling would briefly hold two copies of it beside the
        // render graph, which can exceed the memory limit of a long song.
        let bytes = u64::from(frames) * 2 * depth.bytes_per_sample() + WAV_HEADER_RESERVE;
        let mut wav = Vec::new();
        wav.try_reserve_exact(bytes as usize)
            .map_err(|_| invalid("Wasm memory cannot hold this WAV export"))?;
        let mut writer = WavWriter::from_writer(
            Cursor::new(wav),
            Path::new("memory.wav"),
            snapshot.sample_rate,
            depth,
            dither_seed,
            graph.block_size(),
        )?;
        let mut left = vec![0.0; graph.block_size()];
        let mut right = vec![0.0; graph.block_size()];
        graph.seek(start);
        graph.transport_mut().begin_render(start);
        let mut remaining = frames as usize;
        while remaining > 0 {
            let count = remaining.min(left.len());
            graph.process_offline_block(&mut left[..count], &mut right[..count])?;
            if graph.faulted() {
                return Err(invalid("render graph faulted"));
            }
            writer.write_block(&left[..count], &right[..count])?;
            remaining -= count;
        }
        self.binary = writer.into_inner()?.into_inner();
        Ok(json!({ "bytes": self.binary.len(), "frames": frames.to_string() }))
    }
}
