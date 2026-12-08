use std::collections::BTreeSet;

use oxitone_core::{wire::*, Beat, OxitoneError};
use oxitone_graph::MASTER_MIXER_CHANNEL_ID;

use super::{invalid, options::ProbeNote};
use oxitone_graph::compile::RenderPlan;
use oxitone_transport::event::EventPayload;

/// Choose up to eight frequently performed keys, preserving real velocities. Stable tie-break by pitch.
pub(super) fn probe_notes(
    plan: &RenderPlan,
    channel: &str,
) -> Result<Vec<ProbeNote>, OxitoneError> {
    let mut used = std::collections::BTreeMap::<u8, (usize, f64)>::new();
    for event in plan
        .scheduler
        .events()
        .iter()
        .filter(|e| e.channel_id == channel)
    {
        if let EventPayload::NoteOn { pitch, velocity } = event.payload {
            let entry = used.entry(pitch).or_insert((0, velocity));
            entry.0 += 1;
        }
    }
    let mut keys: Vec<_> = used.into_iter().collect();
    keys.sort_by_key(|(pitch, (count, _))| (std::cmp::Reverse(*count), *pitch));
    keys.truncate(8);
    keys.sort_by_key(|(pitch, _)| *pitch);
    if keys.is_empty() {
        return Err(invalid(
            "no scheduled pitches on this channel; supply explicit probe notes",
        ));
    }
    Ok(keys
        .into_iter()
        .map(|(pitch, (_, velocity))| ProbeNote { pitch, velocity })
        .collect())
}

pub(super) fn bypass(
    snapshot: &ProjectSnapshot,
    instance_id: &str,
    events: &[crate::ParameterEventInput],
) -> Result<(ProjectSnapshot, Vec<crate::ParameterEventInput>), OxitoneError> {
    let mut project = snapshot.clone();
    let (owner, index, effect) = project
        .channels
        .iter_mut()
        .map(|c| (&c.id, &mut c.effect_chain))
        .chain(
            project
                .mixer_channels
                .iter_mut()
                .map(|b| (&b.id, &mut b.inserts)),
        )
        .find_map(|(owner, effects)| {
            effects
                .iter_mut()
                .enumerate()
                .find(|(_, e)| e.instance_id.as_deref() == Some(instance_id))
                .map(|(i, e)| (owner.clone(), i, e))
        })
        .ok_or_else(|| invalid(format!("unknown effect instance {instance_id}")))?;
    effect.bypass = Some(true);
    let address = format!("insert.{index}.bypass");
    let mut removed = BTreeSet::new();
    project.automation.retain(|lane| {
        let t = &lane.target;
        let forced = (t.scope == Some(ParameterScope::EffectHost)
            && t.entity_id == instance_id
            && t.parameter_id == "bypass")
            || (t.scope.is_none() && t.entity_id == owner && t.parameter_id == address);
        if forced {
            removed.insert(lane.id.clone());
        }
        !forced
    });
    if let Some(clips) = &mut project.automation_clips {
        clips.retain(|c| !removed.contains(&c.lane_id));
    }
    let controls = events
        .iter()
        .filter(|e| e.entity_id != owner || e.parameter_id != address)
        .cloned()
        .collect();
    Ok((project, controls))
}

/// Gate only performance clips. Time-varying tempo, playlist automation, graph topology
/// and absolute clip positions stay intact, including controls authored on other tracks.
pub(super) fn selected(
    snapshot: &ProjectSnapshot,
    ids: &[String],
    keep: bool,
) -> Result<ProjectSnapshot, OxitoneError> {
    let selection: BTreeSet<_> = ids.iter().collect();
    if ids.is_empty()
        || selection.len() != ids.len()
        || ids
            .iter()
            .any(|id| !snapshot.tracks.iter().any(|t| &t.id == id))
    {
        return Err(invalid("trackIds must name distinct existing tracks"));
    }
    let mut result = snapshot.clone();
    for clip in &mut result.pattern_clips {
        if selection.contains(&clip.track_id) != keep {
            clip.enabled = Some(false);
        }
    }
    for clip in &mut result.sample_clips {
        if selection.contains(&clip.track_id) != keep {
            clip.enabled = Some(false);
        }
    }
    Ok(result)
}

/// Controlled, isolated instrument input: 120 BPM, one key per bar, 900 ms hold.
pub(super) fn probe(
    snapshot: &ProjectSnapshot,
    channel_id: &str,
    notes: &[ProbeNote],
) -> Result<ProjectSnapshot, OxitoneError> {
    if notes.is_empty()
        || notes.len() > 128
        || notes.iter().any(|n| {
            n.pitch > 127 || !n.velocity.is_finite() || n.velocity <= 0.0 || n.velocity > 1.0
        })
    {
        return Err(invalid(
            "probe requires 1..128 MIDI notes with velocity in (0,1]",
        ));
    }
    let mut channel = snapshot
        .channels
        .iter()
        .find(|c| c.id == channel_id)
        .cloned()
        .ok_or_else(|| invalid("unknown probe channel"))?;
    channel.mixer_channel_id = MASTER_MIXER_CHANNEL_ID.into();
    channel.level = 1.0;
    channel.pan = 0.0;
    channel.mute = None;
    channel.solo = None;
    channel.swing = None;
    channel.effect_chain.clear();
    channel.midi_routes = None;
    for dest in channel
        .output_routes
        .iter_mut()
        .flat_map(|r| r.values_mut())
    {
        *dest = MASTER_MIXER_CHANNEL_ID.into();
    }
    let mut project = snapshot.clone();
    // Choose private fixture IDs outside the source project's entity namespace.
    let mut reserved = BTreeSet::from([
        project.id.clone(),
        channel.id.clone(),
        MASTER_MIXER_CHANNEL_ID.to_owned(),
    ]);
    reserved.extend(project.samples.iter().map(|s| s.id.clone()));
    reserved.extend(channel.instrument.instance_id.iter().cloned());
    let mut new_id = |mut id: String| {
        while !reserved.insert(id.clone()) {
            id.push('_');
        }
        id
    };
    let track = new_id("trk_probe".into());
    let pattern = new_id("pat_probe".into());
    let clip = new_id("pcl_probe".into());
    project.channels = vec![channel];
    project.mixer_channels = vec![MixerChannelSpec {
        id: MASTER_MIXER_CHANNEL_ID.into(),
        name: Some("Master".into()),
        level: 1.0,
        balance: 0.0,
        inserts: vec![],
        sends: vec![],
        insert_routes: None,
        master_send_ratio: None,
        mute: None,
        solo: None,
    }];
    project.markers.clear();
    project.sample_clips.clear();
    project.automation.clear();
    project.automation_clips = None;
    project.tempo_map = vec![TempoSegment {
        start_beat: Beat::ZERO,
        bpm: 120.,
        curve: None,
    }];
    project.time_signature_map = vec![TimeSignatureSegment {
        start_bar: 1,
        numerator: 4,
        denominator: 4,
    }];
    project.tracks = vec![TrackSpec {
        id: track.clone(),
        name: Some("Instrument probe".into()),
        channel_ids: vec![channel_id.into()],
        pattern_clip_ids: vec![clip.clone()],
        sample_clip_ids: vec![],
        tempo: None,
        enabled: None,
        mute: None,
        solo: None,
        midi_channel: None,
    }];
    let performance = notes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            Ok(NoteSpec {
                id: None,
                pitch: n.pitch,
                start: Beat::new(i as i64 * 4, 1)?,
                duration: Beat::new(9, 5)?,
                velocity: n.velocity,
                off_velocity: None,
                chance: None,
                voice: None,
                tags: None,
                origin_key: None,
            })
        })
        .collect::<Result<Vec<_>, OxitoneError>>()?;
    project.patterns = vec![PatternSpec {
        id: pattern.clone(),
        name: None,
        length_beats: Beat::new(notes.len() as i64 * 4, 1)?,
        notes: performance,
        parts: None,
    }];
    project.pattern_clips = vec![PatternClipSpec {
        id: clip,
        pattern_id: pattern,
        track_id: track,
        start_beat: Beat::ZERO,
        duration_beats: None,
        source_offset_beats: None,
        loop_count: None,
        last_beat: None,
        transpose: None,
        velocity_scale: None,
        probability: None,
        source_seed: None,
        enabled: None,
    }];
    Ok(project)
}
