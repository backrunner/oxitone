use super::*;
use oxitone_core::wire::SampleFormat;
use oxitone_graph::abi::{NoteEvent, ParameterEvent, PluginInstance, ProcessContext};
use oxitone_samples::{ChannelLayoutAction, SampleMetadata};

/// Map-backed sample provider for tests.
pub struct MapSamples(pub BTreeMap<String, Arc<PreparedSample>>);

impl SampleProvider for MapSamples {
    fn prepared_sample(&self, sample_id: &str) -> Option<Arc<PreparedSample>> {
        self.0.get(sample_id).cloned()
    }
}

/// Prepared mono/stereo sample at 48 kHz with optional loop points.
pub fn prepared(channels: Vec<Vec<f32>>, loop_points: Option<(u64, u64)>) -> PreparedSample {
    PreparedSample {
        channels,
        sample_rate: 48_000,
        loop_points: loop_points.map(|(start_frame, end_frame)| oxitone_samples::LoopPoints {
            start_frame,
            end_frame,
        }),
        musical_length_beats: None,
        metadata: SampleMetadata {
            sha256: "test".to_string(),
            format: SampleFormat::Wav,
            source_sample_rate: 48_000,
            source_channels: 1,
            source_bit_depth: Some(32),
            channel_layout_action: ChannelLayoutAction::Kept,
            decoder: None,
        },
    }
}

pub fn host() -> HostContext {
    HostContext {
        sample_rate: 48_000.0,
        max_block_size: 128,
    }
}

/// Events for one block.
#[derive(Default)]
pub struct Block<'a> {
    pub notes: Vec<NoteEvent>,
    pub params: Vec<ParameterEvent<'a>>,
}

pub fn note_on(offset: u32, pitch: u8, velocity: f32) -> NoteEvent {
    NoteEvent {
        frame_offset: offset,
        kind: oxitone_graph::abi::NoteEventKind::NoteOn,
        pitch,
        velocity,
        event_token: 0,
    }
}

pub fn note_off(offset: u32, pitch: u8) -> NoteEvent {
    NoteEvent {
        frame_offset: offset,
        kind: oxitone_graph::abi::NoteEventKind::NoteOff,
        pitch,
        velocity: 1.0,
        event_token: 0,
    }
}

pub const FRAMES: usize = 128;

/// Drive `instance` through `blocks` blocks of `FRAMES` frames at 48 kHz,
/// returning the concatenated stereo output.
pub fn run(instance: &mut dyn PluginInstance, blocks: &[Block<'_>]) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::new();
    let mut right = Vec::new();
    for block in blocks {
        let mut l = [0.0f32; FRAMES];
        let mut r = [0.0f32; FRAMES];
        {
            let mut outputs: [&mut [f32]; 2] = [&mut l, &mut r];
            let mut ctx = ProcessContext {
                frames: FRAMES,
                sample_rate: 48_000.0,
                inputs: &[],
                outputs: &mut outputs,
                note_events: &block.notes,
                parameter_events: &block.params,
                sidechain: None,
            };
            instance.process(&mut ctx);
        }
        left.extend_from_slice(&l);
        right.extend_from_slice(&r);
    }
    (left, right)
}

/// `n` silent blocks.
pub fn silence(n: usize) -> Vec<Block<'static>> {
    (0..n).map(|_| Block::default()).collect()
}

pub fn rms(buf: &[f32]) -> f64 {
    if buf.is_empty() {
        return 0.0;
    }
    (buf.iter().map(|&x| (x as f64) * (x as f64)).sum::<f64>() / buf.len() as f64).sqrt()
}

pub fn peak(buf: &[f32]) -> f32 {
    buf.iter().fold(0.0f32, |a, &b| a.max(b.abs()))
}
