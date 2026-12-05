//! Source (builder) order for Track rows and mixer strips.
//!
//! Canonical snapshots list entities by ascending ID, and generated IDs stop sorting in
//! creation order once their serial gains a second base-36 digit. The DAW document
//! reports the builder order; rows, row moves, colors and strip numbers all share it.
use crate::{app::preview::Preview, mixer::model::Strip, playlist::edit::Order};
use oxitone_core::wire::TrackSpec;
use std::collections::HashMap;

/// `items` sorted by their position in `order`; unknown items follow in their
/// existing relative order.
pub fn by_order<'a, T>(items: &'a [T], order: &[String], id: impl Fn(&T) -> &str) -> Vec<&'a T> {
    let rank: HashMap<&str, usize> = order
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i))
        .collect();
    let mut sorted: Vec<_> = items.iter().enumerate().collect();
    sorted.sort_by_key(|(i, item)| rank.get(id(item)).copied().unwrap_or(order.len() + i));
    sorted.into_iter().map(|(_, item)| item).collect()
}

impl Preview {
    fn source_order(&self) -> Option<&Order> {
        self.document.view.as_ref()?.arrangement_order.as_ref()
    }

    pub fn ordered_tracks(&self) -> Vec<&TrackSpec> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        let tracks = &project.snapshot.tracks;
        match self.source_order() {
            Some(order) => by_order(tracks, &order.tracks, |t| t.id.as_str()),
            None => tracks.iter().collect(),
        }
    }

    /// Color of a Track row; Channels and piano notes reuse it.
    pub fn track_tint(&self, track_id: &str) -> Option<u32> {
        self.ordered_tracks()
            .iter()
            .position(|t| t.id == track_id)
            .map(|index| self.theme.track(index))
    }

    /// Channel strips then buses in source order; Master keeps its own pinned slot.
    pub fn ordered_strips(&self) -> Vec<&Strip> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        let strips = crate::mixer::model::strips(project);
        match self.source_order() {
            Some(order) => {
                let combined: Vec<String> = order
                    .channels
                    .iter()
                    .chain(&order.mixer_channels)
                    .cloned()
                    .collect();
                by_order(strips, &combined, |s| s.id.as_str())
            }
            None => strips.iter().collect(),
        }
    }

    pub fn strip_tint(&self, strip: &Strip) -> u32 {
        if strip.id == "mix_master" {
            return self.theme.gold;
        }
        self.ordered_tracks()
            .iter()
            .position(|t| t.channel_ids.contains(&strip.id))
            .map_or(self.theme.track(strip.color_index), |index| {
                self.theme.track(index)
            })
    }

    /// One-based strip number in display order (Master is 0).
    pub fn strip_number(&self, strip: &Strip) -> usize {
        self.ordered_strips()
            .iter()
            .filter(|s| s.id != "mix_master")
            .position(|s| s.id == strip.id)
            .map_or(strip.index, |index| index + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::by_order;

    #[test]
    fn follows_builder_order_and_keeps_unknown_items_stable() {
        // Canonical order sorts "trk_10…" before "trk_2…" although it was created later.
        let canonical = ["trk_10a", "trk_2b", "trk_9c", "trk_new"];
        let order = ["trk_2b".to_string(), "trk_9c".into(), "trk_10a".into()];
        let sorted = by_order(&canonical, &order, |s| s);
        assert_eq!(sorted, [&"trk_2b", &"trk_9c", &"trk_10a", &"trk_new"]);
        let empty = by_order(&canonical, &[], |s| s);
        assert_eq!(empty, canonical.iter().collect::<Vec<_>>());
    }
}
