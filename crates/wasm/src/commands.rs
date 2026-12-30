//! Versioned control messages, intentionally separate from the block processor.
use crate::engine::{invalid, Engine};
use oxitone_core::{
    wire::{BitDepth, Dither, ProjectSnapshot, ResampleQuality, SampleFormat, SampleInfo},
    Beat, OxitoneError,
};
#[cfg(feature = "midi-export")]
use oxitone_render::midi::{export_midi, MidiExportOptions};
use oxitone_render::ParameterEventInput;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    protocol_version: String,
    #[serde(flatten)]
    command: Command,
}

#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum Command {
    Compile {
        snapshot: ProjectSnapshot,
    },
    ImportSample {
        format: SampleFormat,
    },
    ImportSampleChunk {
        format: SampleFormat,
        offset: usize,
        total_bytes: usize,
    },
    StageSampleChunk {
        info: Box<SampleInfo>,
        offset: usize,
        total_bytes: usize,
    },
    CancelSampleImport,
    State,
    Transport {
        command: String,
        frame: Option<String>,
        loop_region: Option<[String; 2]>,
    },
    SetParameter {
        entity_id: String,
        parameter_id: String,
        value: f64,
        at_frame: Option<String>,
    },
    RenderWav {
        frames: u32,
        start_frame: Option<String>,
        bit_depth: Option<BitDepth>,
        dither: Option<Dither>,
        #[serde(default)]
        resample_quality: ResampleQuality,
    },
    ExportMidi {
        #[cfg(feature = "midi-export")]
        #[serde(default)]
        options: MidiExportOptions,
        #[cfg(not(feature = "midi-export"))]
        #[serde(default)]
        options: Value,
    },
    ResolveBeatDuration {
        snapshot: ProjectSnapshot,
        start_beat: Beat,
        duration_seconds: f64,
    },
    Dispose,
}

fn frame(value: Option<String>) -> Result<Option<u64>, OxitoneError> {
    value
        .map(|v| {
            let frame = v
                .parse::<u64>()
                .map_err(|_| invalid("frame must be an unsigned decimal string"))?;
            if frame > 9_007_199_254_740_991 {
                return Err(invalid("frame must be between zero and 2^53-1"));
            }
            Ok(frame)
        })
        .transpose()
}

impl Engine {
    pub fn command(&mut self, request: Request, bytes: &[u8]) -> Result<Value, OxitoneError> {
        // Binary outputs expire at the next command. Release the previous
        // export before staging an upload or preparing another graph.
        self.binary = Vec::new();
        let version = oxitone_core::version::check_protocol_version(&request.protocol_version);
        if version.is_err()
            || !matches!(
                request.command,
                Command::ImportSampleChunk { .. } | Command::StageSampleChunk { .. }
            )
        {
            self.upload = None;
        }
        version?;
        match request.command {
            Command::Compile { snapshot } => self.compile(snapshot),
            Command::ImportSample { format } => self.store_sample(bytes.into(), format),
            Command::ImportSampleChunk {
                format,
                offset,
                total_bytes,
            } => self.import_chunk(bytes, format, offset, total_bytes),
            Command::StageSampleChunk {
                info,
                offset,
                total_bytes,
            } => self.stage_chunk(bytes, *info, offset, total_bytes),
            Command::CancelSampleImport => Ok(Value::Null),
            Command::State => self.state(),
            Command::Transport {
                command,
                frame: input,
                loop_region,
            } => {
                let position = frame(input)?;
                let region = loop_region
                    .map(|[a, b]| -> Result<_, OxitoneError> {
                        let a = frame(Some(a))?.unwrap();
                        let b = frame(Some(b))?.unwrap();
                        if b <= a {
                            return Err(invalid("loop end must be after start"));
                        }
                        Ok((a, b))
                    })
                    .transpose()?;
                let graph = self.graph_mut()?;
                match command.as_str() {
                    "play" => {
                        let at = position.unwrap_or(graph.transport().cursor);
                        if position.is_some() {
                            graph.seek(at);
                        }
                        graph.transport_mut().play_from(at, region);
                    }
                    "pause" => graph.transport_mut().pause(),
                    "stop" => {
                        graph.seek(0);
                        graph.transport_mut().stop();
                    }
                    "seek" => graph.seek(position.ok_or_else(|| invalid("seek requires frame"))?),
                    _ => return Err(invalid("unknown transport command")),
                }
                self.state()
            }
            Command::SetParameter {
                entity_id,
                parameter_id,
                value,
                at_frame,
            } => {
                let graph = self.graph_mut()?;
                let event = ParameterEventInput {
                    entity_id,
                    parameter_id,
                    value,
                    at_frame: frame(at_frame)?.or(Some(graph.transport().cursor)),
                };
                graph.enqueue_parameter(&event)?;
                #[cfg(feature = "wav-export")]
                self.parameter_events.push(event);
                Ok(Value::Null)
            }
            Command::RenderWav {
                frames,
                start_frame,
                bit_depth,
                dither,
                resample_quality,
            } => {
                #[cfg(feature = "wav-export")]
                {
                    self.wav(
                        frames,
                        frame(start_frame)?.unwrap_or(0),
                        bit_depth.unwrap_or_default(),
                        dither.unwrap_or_default(),
                        resample_quality,
                    )
                }
                #[cfg(not(feature = "wav-export"))]
                {
                    let _ = (frames, start_frame, bit_depth, dither, resample_quality);
                    Err(invalid("WAV export is not enabled in this Wasm build"))
                }
            }
            Command::ExportMidi { options } => {
                #[cfg(feature = "midi-export")]
                {
                    let snapshot = self
                        .snapshot
                        .as_ref()
                        .ok_or_else(|| invalid("compile a project first"))?;
                    let exported = export_midi(snapshot, &options).map_err(|e| e.error)?;
                    self.binary = exported.bytes;
                    Ok(json!({ "bytes": self.binary.len(), "diagnostics": exported.diagnostics }))
                }
                #[cfg(not(feature = "midi-export"))]
                {
                    let _ = options;
                    Err(invalid("MIDI export is not enabled in this Wasm build"))
                }
            }
            Command::ResolveBeatDuration {
                snapshot,
                start_beat,
                duration_seconds,
            } => {
                oxitone_core::version::check_protocol_version(&snapshot.protocol_version)?;
                let beats = oxitone_graph::compile::resolve_beat_duration(
                    &snapshot,
                    start_beat,
                    duration_seconds,
                )?;
                Ok(json!(beats))
            }
            Command::Dispose => {
                *self = Engine::new()?;
                Ok(Value::Null)
            }
        }
    }
}
