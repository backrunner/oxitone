use super::{
    capture::{Note, Signal},
    io_error,
    spectrum::column,
    timeline::Timeline,
    AudioTap,
};
use crate::RenderGraph;
use oxitone_core::{wire::ProjectSnapshot, OxitoneError};
use serde_json::json;
use std::{
    collections::{BTreeMap, VecDeque},
    fs::File,
    io::{BufWriter, Write},
    path::Path,
};

type NoteKey = (String, String, u8);
pub(super) struct TrackActivity {
    pub name: String,
    pub columns: Vec<u8>,
    pub count: u64,
}
pub(super) struct Score {
    output: BufWriter<File>,
    held: BTreeMap<NoteKey, VecDeque<(u64, f64)>>,
    started: bool,
    pub pitches: Vec<[u8; 128]>,
    pub channel_pitches: BTreeMap<String, Vec<[u8; 128]>>,
    pub clip_columns: BTreeMap<String, std::ops::RangeInclusive<usize>>,
    pub note_ons: u64,
    pub tracks: BTreeMap<String, TrackActivity>,
    pub first_notes: BTreeMap<(String, String), FirstNote>,
}
pub(super) struct FirstNote {
    pub frame: u64,
    pub pitch: u8,
    pub off: Option<u64>,
}
impl Score {
    pub fn new(dir: &Path, columns: usize, signals: &[Signal]) -> Result<Self, OxitoneError> {
        let mut channel_pitches = BTreeMap::new();
        for s in signals {
            if let AudioTap::Instrument { channel_id, .. }
            | AudioTap::PostInserts { channel_id }
            | AudioTap::PostFader { channel_id } = &s.tap
            {
                channel_pitches
                    .entry(channel_id.clone())
                    .or_insert_with(|| vec![[0; 128]; columns]);
            }
        }
        Ok(Self {
            output: BufWriter::new(File::create(dir.join("events.ndjson")).map_err(io_error)?),
            held: BTreeMap::new(),
            started: false,
            pitches: vec![[0; 128]; columns],
            channel_pitches,
            clip_columns: BTreeMap::new(),
            note_ons: 0,
            tracks: BTreeMap::new(),
            first_notes: BTreeMap::new(),
        })
    }
    pub fn sample_activity(
        &mut self,
        project: &ProjectSnapshot,
        graph: &RenderGraph,
        t: &Timeline,
    ) {
        for track in &project.tracks {
            self.tracks.insert(
                track.id.clone(),
                TrackActivity {
                    name: track.name.clone().unwrap_or_else(|| track.id.clone()),
                    columns: vec![0; t.columns],
                    count: 0,
                },
            );
        }
        let sources: BTreeMap<_, _> = project
            .sample_clips
            .iter()
            .map(|s| (&s.id, &s.track_id))
            .collect();
        for clip in graph
            .plan
            .sample_clips
            .iter()
            .filter(|c| c.enabled && !c.channels.is_empty())
        {
            if let Some(range) = column_range(clip.start_frame, clip.end_frame, t) {
                self.clip_columns.insert(clip.id.clone(), range.clone());
                if let Some(track) = self.tracks.get_mut(sources[&clip.id]) {
                    track.columns[range].fill(255);
                }
            }
        }
    }
    fn enter(&mut self, start: u64) -> Result<(), OxitoneError> {
        if self.started {
            return Ok(());
        }
        self.started = true;
        for ((track, channel, pitch), notes) in &self.held {
            for (on, velocity) in notes {
                writeln!(
                    self.output,
                    "{}",
                    json!({"kind":"heldAtStart","frame":start.to_string(),"onFrame":on.to_string(),
                    "trackId":track,"channelId":channel,"pitch":pitch,"velocity":velocity})
                )
                .map_err(io_error)?;
            }
        }
        Ok(())
    }
    fn span(
        pitches: &mut [[u8; 128]],
        channel: Option<&mut Vec<[u8; 128]>>,
        track: Option<&mut TrackActivity>,
        pitch: u8,
        frames: std::ops::Range<u64>,
        velocity: f64,
        t: &Timeline,
    ) {
        let Some(range) = column_range(frames.start, frames.end, t) else {
            return;
        };
        let strength = (velocity * 255.).round().clamp(1., 255.) as u8;
        if let Some(track) = track {
            for value in &mut track.columns[range.clone()] {
                *value = (*value).max(strength);
            }
        }
        for roll in std::iter::once(pitches).chain(channel.map(Vec::as_mut_slice)) {
            for col in &mut roll[range.clone()] {
                col[pitch as usize] = col[pitch as usize].max(strength);
            }
        }
    }
    pub fn block(
        &mut self,
        notes: &[Note],
        block_end: u64,
        t: &Timeline,
    ) -> Result<(), OxitoneError> {
        for n in notes {
            if n.frame >= t.end {
                break;
            }
            if n.frame >= t.start {
                self.enter(t.start)?;
                writeln!(self.output,"{}",json!({"kind":if n.on{"noteOn"}else{"noteOff"},"frame":n.frame.to_string(),
                    "scheduledFrameBeforeSwing":n.authored_frame.to_string(),"trackId":n.track,"channelId":n.channel,
                    "pitch":n.pitch,"velocity":n.velocity})).map_err(io_error)?;
                self.note_ons += u64::from(n.on);
                if n.on {
                    self.first_notes
                        .entry((n.track.clone(), n.channel.clone()))
                        .or_insert(FirstNote {
                            frame: n.frame,
                            pitch: n.pitch,
                            off: None,
                        });
                }
                if let Some(track) = self.tracks.get_mut(&n.track) {
                    track.count += u64::from(n.on);
                }
            }
            let key = (n.track.clone(), n.channel.clone(), n.pitch);
            if n.on {
                self.held
                    .entry(key)
                    .or_default()
                    .push_back((n.frame, n.velocity));
            } else if let Some(queue) = self.held.get_mut(&key) {
                if let Some((on, velocity)) = queue.pop_front() {
                    if let Some(first) = self
                        .first_notes
                        .get_mut(&(n.track.clone(), n.channel.clone()))
                    {
                        if first.frame == on && first.pitch == n.pitch {
                            first.off = Some(n.frame);
                        }
                    }
                    Self::span(
                        &mut self.pitches,
                        self.channel_pitches.get_mut(&n.channel),
                        self.tracks.get_mut(&n.track),
                        n.pitch,
                        on..n.frame,
                        velocity,
                        t,
                    );
                }
                if queue.is_empty() {
                    self.held.remove(&key);
                }
            }
        }
        if block_end > t.start {
            self.enter(t.start)?;
        }
        Ok(())
    }
    pub fn finish(&mut self, t: &Timeline) -> Result<(), OxitoneError> {
        for ((track, channel, pitch), notes) in &self.held {
            for &(on, v) in notes {
                Self::span(
                    &mut self.pitches,
                    self.channel_pitches.get_mut(channel),
                    self.tracks.get_mut(track),
                    *pitch,
                    on..t.end,
                    v,
                    t,
                );
            }
        }
        self.output.flush().map_err(io_error)
    }
}

fn column_range(start: u64, end: u64, t: &Timeline) -> Option<std::ops::RangeInclusive<usize>> {
    if end <= start || end <= t.start || start >= t.end {
        return None;
    }
    Some(
        column(start.saturating_sub(t.start), t.end - t.start, t.columns)
            ..=column(
                (end - 1).saturating_sub(t.start),
                t.end - t.start,
                t.columns,
            ),
    )
}
