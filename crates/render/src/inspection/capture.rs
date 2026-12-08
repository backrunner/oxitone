use crate::{channel::ChannelNode, graph::observe::Observer, RenderGraph};
use oxitone_core::{wire::ProjectSnapshot, OxitoneError};
use oxitone_graph::MASTER_MIXER_CHANNEL_ID;
use oxitone_transport::event::{EventPayload, ScheduledEvent};

use super::{invalid, AudioTap};

#[derive(Clone, Copy)]
enum Position {
    Master,
    Instrument(usize, Option<usize>),
    Clip(usize),
    Inserts(usize),
    Fader(usize),
    Bus(usize),
    Send,
}

pub(super) struct Signal {
    pub tap: AudioTap,
    pub name: String,
    pub latency: u64,
    position: Position,
    pub pcm: [Vec<f32>; 2],
}

impl Signal {
    fn write(&mut self, offset: usize, left: &[f32], right: &[f32]) {
        let end = offset + left.len();
        self.pcm[0][offset..end].copy_from_slice(left);
        self.pcm[1][offset..end].copy_from_slice(right);
    }

    pub fn resolve(
        tap: AudioTap,
        graph: &RenderGraph,
        project: &ProjectSnapshot,
    ) -> Result<Self, OxitoneError> {
        let ch = |id: &str| {
            graph
                .channel_index
                .get(id)
                .copied()
                .ok_or_else(|| invalid(format!("unknown channel {id}")))
        };
        let latency = |c: &ChannelNode| {
            c.instrument.latency_frames()
                + c.inserts
                    .iter()
                    .map(|i| i.instance.latency_frames())
                    .sum::<u64>()
        };
        let (position, name, latency) = match &tap {
            AudioTap::Master => (
                Position::Master,
                "Master".into(),
                graph.graph_latency_frames(),
            ),
            AudioTap::Clip { clip_id } => {
                let idx = graph
                    .plan
                    .sample_clips
                    .iter()
                    .position(|c| &c.id == clip_id)
                    .ok_or_else(|| invalid(format!("unknown sample clip {clip_id}")))?;
                (Position::Clip(idx), clip_id.clone(), 0)
            }
            AudioTap::Instrument { channel_id, .. }
            | AudioTap::PostInserts { channel_id }
            | AudioTap::PostFader { channel_id } => {
                let idx = ch(channel_id)?;
                let node = &graph.channels[idx];
                let label = project
                    .channels
                    .iter()
                    .find(|c| &c.id == channel_id)
                    .and_then(|c| c.name.as_deref())
                    .unwrap_or(channel_id);
                match &tap {
                    AudioTap::Instrument { port, .. } => {
                        let route = if *port == 0 {
                            None
                        } else {
                            let route = node
                                .output_routes
                                .iter()
                                .position(|r| r.bus_index == *port)
                                .ok_or_else(|| {
                                    invalid(format!(
                                        "instrument {channel_id} has no active output port {port}"
                                    ))
                                })?;
                            Some(route)
                        };
                        (
                            Position::Instrument(idx, route),
                            format!("{label} / instrument {port}"),
                            node.instrument.latency_frames(),
                        )
                    }
                    AudioTap::PostInserts { .. } => (
                        Position::Inserts(idx),
                        format!("{label} / post-inserts"),
                        latency(node),
                    ),
                    _ => (
                        Position::Fader(idx),
                        format!("{label} / post-fader"),
                        latency(node),
                    ),
                }
            }
            AudioTap::Bus { bus_id } | AudioTap::MasterSend { bus_id } => {
                let idx = graph
                    .mixer
                    .bus_index(bus_id)
                    .ok_or_else(|| invalid(format!("unknown bus {bus_id}")))?;
                let pdc = graph.mixer.pdc_plan();
                let channel_delay = graph.channels.iter().map(latency).max().unwrap_or(0);
                let label = project
                    .mixer_channels
                    .iter()
                    .find(|b| &b.id == bus_id)
                    .and_then(|b| b.name.as_deref())
                    .unwrap_or(bus_id);
                if matches!(tap, AudioTap::Bus { .. }) {
                    (
                        Position::Bus(idx),
                        format!("{label} / bus"),
                        channel_delay + pdc.bus_output_latency[bus_id],
                    )
                } else {
                    if bus_id == MASTER_MIXER_CHANNEL_ID {
                        return Err(invalid("master cannot send to itself"));
                    }
                    (
                        Position::Send,
                        format!("{label} / direct send"),
                        channel_delay + pdc.bus_input_latency[MASTER_MIXER_CHANNEL_ID],
                    )
                }
            }
        };
        Ok(Self {
            tap,
            position,
            name,
            latency,
            pcm: std::array::from_fn(|_| vec![0.; graph.block_size]),
        })
    }
}

pub(super) struct Note {
    pub frame: u64,
    pub authored_frame: u64,
    pub track: String,
    pub channel: String,
    pub pitch: u8,
    pub on: bool,
    pub velocity: f64,
}

#[derive(Default)]
pub(super) struct Capture {
    offset: usize,
    pub signals: Vec<Signal>,
    pub notes: Vec<Note>,
}

impl Capture {
    pub fn begin_block(&mut self) {
        for s in &mut self.signals {
            if matches!(s.position, Position::Clip(_)) {
                for side in &mut s.pcm {
                    side.fill(0.);
                }
            }
        }
        self.notes.clear();
    }
}

impl Observer for Capture {
    fn offset(&mut self, offset: usize) {
        self.offset = offset;
    }
    fn event(&mut self, frame: u64, e: &ScheduledEvent) {
        let (on, pitch, velocity) = match e.payload {
            EventPayload::NoteOn { pitch, velocity } => (true, pitch, velocity),
            EventPayload::NoteOff { pitch, velocity } => (false, pitch, velocity),
        };
        self.notes.push(Note {
            frame,
            authored_frame: e.frame,
            track: e.track_id.clone(),
            channel: e.channel_id.clone(),
            pitch,
            on,
            velocity,
        });
    }
    fn instruments(&mut self, first: usize, channels: &[ChannelNode], n: usize) {
        for s in &mut self.signals {
            let Position::Instrument(index, route) = s.position else {
                continue;
            };
            let Some(node) = index.checked_sub(first).and_then(|i| channels.get(i)) else {
                continue;
            };
            let (left, right) = match route {
                None => (&node.dry_l, &node.dry_r),
                Some(i) => (&node.output_routes[i].left, &node.output_routes[i].right),
            };
            s.write(self.offset, &left[..n], &right[..n]);
        }
    }
    fn clip(&mut self, index: usize, left: &[f32], right: &[f32]) {
        for s in &mut self.signals {
            if matches!(s.position, Position::Clip(i) if i==index) {
                s.write(self.offset, left, right);
            }
        }
    }
    fn output(&mut self, graph: &RenderGraph, l: &[f32], r: &[f32]) {
        let n = l.len();
        for s in &mut self.signals {
            let (left, right): (&[f32], &[f32]) = match s.position {
                Position::Master => (l, r),
                Position::Fader(i) => (&graph.channels[i].out_l, &graph.channels[i].out_r),
                Position::Inserts(i) => (&graph.channels[i].dry_l, &graph.channels[i].dry_r),
                Position::Bus(i) => graph.mixer.preview_output(i),
                Position::Send => {
                    let AudioTap::MasterSend { bus_id } = &s.tap else {
                        unreachable!()
                    };
                    let (l, r) = graph
                        .mixer
                        .stem_output(bus_id)
                        .expect("enabled, resolved non-master stem");
                    (&l[self.offset..], &r[self.offset..])
                }
                Position::Instrument(..) | Position::Clip(_) => continue,
            };
            s.write(self.offset, &left[..n], &right[..n]);
        }
    }
}
