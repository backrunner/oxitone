//! Track-to-channel membership: which channels a track plays, and which ones nothing can play.

use std::collections::BTreeMap;

use oxitone_core::wire::ProjectSnapshot;

pub(super) fn collect_channel_tracks(snapshot: &ProjectSnapshot) -> BTreeMap<String, Vec<String>> {
    let mut channel_tracks: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut tracks: Vec<&_> = snapshot.tracks.iter().collect();
    oxitone_core::sort::stable_sort_by(&mut tracks, |a, b| a.id.cmp(&b.id));
    for track in tracks {
        let mut channel_ids: Vec<&str> = track.channel_ids.iter().map(String::as_str).collect();
        for clip in snapshot
            .pattern_clips
            .iter()
            .filter(|clip| clip.track_id == track.id && clip.enabled != Some(false))
        {
            if let Some(parts) = snapshot
                .patterns
                .iter()
                .find(|pattern| pattern.id == clip.pattern_id)
                .and_then(|pattern| pattern.parts.as_ref())
            {
                channel_ids.extend(parts.iter().map(|part| part.channel_id.as_str()));
            }
        }
        oxitone_core::sort::stable_sort(&mut channel_ids);
        channel_ids.dedup();
        for id in channel_ids {
            channel_tracks
                .entry(id.to_string())
                .or_default()
                .push(track.id.clone());
        }
    }
    channel_tracks
}

/// A channel rests when it belongs to tracks and every one of them is turned off. Muted tracks stay
/// ready, because unmuting is a performance gesture. Channels outside any track are left alone.
pub(super) fn only_disabled_tracks(
    snapshot: &ProjectSnapshot,
    tracks: Option<&Vec<String>>,
) -> bool {
    tracks.is_some_and(|ids| {
        ids.iter().all(|id| {
            snapshot
                .tracks
                .iter()
                .any(|track| track.id == *id && track.enabled == Some(false))
        })
    })
}
