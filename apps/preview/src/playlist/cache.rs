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

/// Automation lane, clip length bits and sample count.
pub type CurveKey = (String, u64, usize);

#[derive(Default)]
pub struct PlaylistCache {
    pub end: OnceLock<f64>,
    pub placements: OnceLock<Vec<Clip>>,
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
mod tests {
    use super::*;

    #[test]
    fn memo_builds_once_per_key_and_stays_bounded() {
        let memo = Memo::<usize, usize>::default();
        let mut builds = 0;
        for _ in 0..3 {
            memo.get(7, || {
                builds += 1;
                Arc::new(49)
            });
        }
        assert_eq!(builds, 1);
        for key in 0..LIMIT + 1 {
            memo.get(key, || Arc::new(key));
        }
        assert!(memo.0.lock().unwrap().len() <= LIMIT);
        assert_eq!(*memo.get(LIMIT, || unreachable!()), LIMIT);
    }
}
