use super::{traffic_light_position_for, TITLEBAR_BORDER};
use crate::ui::tokens::size as token_size;
use gpui::{px, size};

#[test]
fn centers_traffic_lights_on_titlebar_content_midline() {
    let inner_center = (token_size::TITLEBAR - TITLEBAR_BORDER) * 0.5;
    for (width, height) in [(14., 14.), (14., 16.)] {
        let origin = traffic_light_position_for(size(px(width), px(height)));
        assert_eq!(f32::from(origin.x) + width * 0.5, inner_center);
        assert_eq!(f32::from(origin.y) + height * 0.5, inner_center);
    }
}
