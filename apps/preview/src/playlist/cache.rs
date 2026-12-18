//! Per-revision Playlist geometry. An accepted ViewProject never changes, so placements, Pattern
//! previews and curve samples are derived once instead of on every scroll, drag or playhead frame.
use crate::{pattern::preview::PatternPreview, playlist::actions::Clip};
use std::{
    collections::HashMap,
    hash::Hash,
    sync::{Arc, Mutex, OnceLock},
};

/// Distinct entries kept per revision; zooming adds one curve per distinct clip width.
const LIMIT: usize = 4096;

/// Automation lane, source offset bits, clip length bits and sample count.
pub type CurveKey = (String, u64, u64, usize);

#[derive(Default)]
pub struct PlaylistCache {
    pub end: OnceLock<f64>,
    pub placements: OnceLock<Vec<Clip>>,
    pub overview: Memo<Vec<String>, [super::overview::Span]>,
    /// Keyed by Pattern id and shared by all of its clips.
    pub patterns: Memo<String, PatternPreview>,
    pub curves: Memo<CurveKey, [f32]>,
}

/// UI-thread memo that is still `Sync`, because accepted projects cross from the engine thread.
pub struct Memo<K, V: ?Sized>(Mutex<HashMap<K, Arc<V>>>);

impl<K, V: ?Sized> Default for Memo<K, V> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<K: Hash + Eq, V: ?Sized> Memo<K, V> {
    pub fn get(&self, key: K, build: impl FnOnce() -> Arc<V>) -> Arc<V> {
        let mut map = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(value) = map.get(&key) {
            return value.clone();
        }
        if map.len() >= LIMIT {
            map.clear();
        }
        let value = build();
        map.insert(key, value.clone());
        value
    }
}

#[cfg(test)]
#[path = "../../tests/unit/playlist/cache.rs"]
mod tests;
