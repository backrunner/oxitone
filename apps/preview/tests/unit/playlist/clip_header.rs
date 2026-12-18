use super::ClipLayout;
use gpui::{px, size};

#[test]
fn compact_clips_keep_a_body_for_dragging_and_separate_trim_targets() {
    for width in [2., 4., 8., 12., 19., 21., 24., 39., 40., 96., 4096.] {
        let layout = ClipLayout::new(width, 44.);
        let available = width - 2.;
        assert!(f32::from(layout.handle.width) * 2. <= available);
        assert!(layout.inset * 2. <= available);
        if available < 20. {
            assert!(layout.handle.height <= px(11.));
        } else {
            assert_eq!(layout.handle, size(px(6.), px(42.)));
        }
        assert_eq!(layout.header, if width < 40. { 5. } else { 16. });
    }
}

#[test]
fn sliding_caption_never_runs_past_the_right_edge() {
    assert_eq!(ClipLayout::new(60., 44.).label_offset(46.), 0.);
    let layout = ClipLayout::new(300., 44.);
    assert_eq!(layout.label_offset(-50.), 0.);
    assert_eq!(layout.label_offset(38.), 38.);
    assert_eq!(layout.label_offset(280.), 236.);
}
