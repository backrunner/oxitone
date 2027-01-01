use std::collections::BTreeMap;
use std::sync::Arc;

use oxitone_core::wire::{ResampleQuality, SampleFormat};
use oxitone_core::OxitoneError;
use oxitone_graph::abi::{
    CreateContext, HostCallbacks, HostContext, NoteEvent, ParameterEvent, Plugin, PluginInstance,
    PluginResources, PreparedResource, ProcessContext,
};
use oxitone_samples::{ChannelLayoutAction, PreparedSample, SampleMetadata};

/// Map-backed sample provider implementing unified ABI 1.0 [`HostCallbacks`].
pub struct MapSamples(pub BTreeMap<String, Arc<PreparedSample>>);

impl HostCallbacks for MapSamples {
    fn resolve_sample(&self, sample_id: &str) -> Option<Arc<PreparedSample>> {
        self.0.get(sample_id).cloned()
    }
}

/// Build an instance through the unified ABI 1.0 [`Plugin::try_create_v3`] entry.
pub fn create_v3(
    plugin: &dyn Plugin,
    host: &HostContext,
    parameters: &BTreeMap<String, f64>,
    resource_bindings: Option<&BTreeMap<String, String>>,
    state: Option<&serde_json::Value>,
    samples: Option<&MapSamples>,
) -> Result<Box<dyn PluginInstance>, OxitoneError> {
    let mut resources = PluginResources::new();
    if let Some(bindings) = resource_bindings {
        for (slot, sample_id) in bindings {
            let sample = samples
                .and_then(|s| s.0.get(sample_id))
                .cloned()
                .ok_or_else(|| {
                    OxitoneError::with_path(
                        oxitone_core::codes::ASSET_UNAVAILABLE,
                        format!("sample {sample_id:?} is not prepared"),
                        format!("$.resources.{slot}"),
                    )
                })?;
            resources.insert(slot.clone(), PreparedResource::SamplePcm(sample));
        }
    }
    let ctx = CreateContext {
        host,
        resample_quality: ResampleQuality::Sinc256,
        parameters,
        state,
        resources: &resources,
        callbacks: samples.map(|s| s as &dyn HostCallbacks),
    };
    plugin.try_create_v3(&ctx)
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

pub trait AsInstance {
    fn as_inst(&mut self) -> &mut dyn PluginInstance;
}
impl AsInstance for dyn PluginInstance + '_ {
    fn as_inst(&mut self) -> &mut dyn PluginInstance {
        self
    }
}
impl AsInstance for Box<dyn PluginInstance> {
    fn as_inst(&mut self) -> &mut dyn PluginInstance {
        self.as_mut()
    }
}
impl AsInstance for crate::wavetable::WavetableSynthInstance {
    fn as_inst(&mut self) -> &mut dyn PluginInstance {
        self
    }
}

pub fn run<I: AsInstance + ?Sized>(instance: &mut I, blocks: &[Block<'_>]) -> (Vec<f32>, Vec<f32>) {
    let instance = instance.as_inst();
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
                transport: None,
            };
            instance.process(&mut ctx);
        }
        left.extend_from_slice(&l);
        right.extend_from_slice(&r);
    }
    (left, right)
}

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

/// Share of the energy above `hz`, in dB. The window keeps leakage below -120 dB.
pub(crate) fn energy_above_db(pcm: &[f32], hz: f64, rate: f64) -> f64 {
    let n = pcm.len();
    let mut data: Vec<(f64, f64)> = pcm
        .iter()
        .enumerate()
        .map(|(i, &x)| {
            let phase = std::f64::consts::TAU * i as f64 / n as f64;
            let window = 0.35875 - 0.48829 * phase.cos() + 0.14128 * (2. * phase).cos()
                - 0.01168 * (3. * phase).cos();
            (f64::from(x) * window, 0.)
        })
        .collect();
    oxitone_dsp::fft::Fft::new(n).forward(&mut data);
    let power: Vec<f64> = data[1..n / 2]
        .iter()
        .map(|(re, im)| re * re + im * im)
        .collect();
    let first = (hz * n as f64 / rate) as usize;
    10. * (power[first..].iter().sum::<f64>() / power.iter().sum::<f64>()).log10()
}
