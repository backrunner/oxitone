use super::fits;
use gpui::{point, px, size, Bounds};

#[test]
fn piano_labels_only_draw_inside_the_current_lane() {
    let viewport = Bounds::new(point(px(50.), px(26.)), size(px(340.), px(144.)));
    for (x, y, within) in [
        (50., 26., true),
        (365., 160., true),
        (49., 38., false),
        (365.1, 48., false),
        (53., 25.9, false),
        (360., 160.1, false),
    ] {
        let label = Bounds::new(point(px(x), px(y)), size(px(25.), px(10.)));
        assert_eq!(fits(viewport, label), within);
    }
}
