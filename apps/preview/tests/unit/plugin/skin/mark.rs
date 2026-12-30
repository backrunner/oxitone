use super::for_device;
use crate::plugin::skin::palette::tests::DEVICES;
use std::{collections::HashSet, sync::Arc};

#[test]
fn native_marks_have_distinct_atlas_keys_and_visible_silhouettes_at_small_sizes() {
    let renderer = gpui::SvgRenderer::new(Arc::new(()));
    for width in [20., 22., 24., 30., 32.] {
        let mut keys = HashSet::new();
        let mut masks = HashSet::new();
        for id in DEVICES {
            let mark = for_device(id).unwrap();
            assert!(keys.insert(mark.key), "duplicate atlas key for {id}");
            let image = renderer
                .render_single_frame(mark.data, width / 32.)
                .unwrap();
            let mask = image
                .as_bytes(0)
                .unwrap()
                .chunks_exact(4)
                .map(|pixel| pixel[3])
                .collect::<Vec<_>>();
            let coverage = mask.iter().map(|&a| a as f32 / 255.).sum::<f32>() / mask.len() as f32;
            assert!((0.17..0.60).contains(&coverage), "{id} {width} {coverage}");
            assert!(masks.insert(mask), "duplicate silhouette for {id}");
        }
    }
    assert!(for_device("external").is_none());
}
