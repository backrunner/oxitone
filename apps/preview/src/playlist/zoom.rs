//! Keep the beat under the cursor stable while zooming. Toolbar commands use the center.
use crate::app::preview::Preview;
use gpui::{point, px, Pixels};

fn offset(old: f32, next: f32, left: f32, anchor: f32, viewport: f32, beats: f32) -> f32 {
    let beat = (left + anchor.clamp(0., viewport)) / old;
    (beat * next - anchor.clamp(0., viewport)).clamp(0., (beats * next - viewport).max(0.))
}

pub(crate) fn apply(view: &mut Preview, factor: f32, pointer: Option<Pixels>) {
    let Some(project) = view.project.as_ref() else {
        return;
    };
    let scroll = &view.workspace.arrangement;
    let at = view.document.playlist.viewport.get();
    let viewport = f32::from(at.size.width).max(1.);
    let anchor = pointer.map_or(viewport / 2., |x| f32::from(x - at.left()));
    let next = (view.zoom * factor).clamp(0.01, 120.);
    let left = offset(
        view.zoom,
        next,
        -f32::from(scroll.offset().x),
        anchor,
        viewport,
        (project.end() as f32 + 8.).max(16.),
    );
    view.workspace.playlist_fitted = true;
    view.zoom = next;
    scroll.set_offset(point(px(-left), scroll.offset().y));
}

#[cfg(test)]
#[path = "../../tests/unit/playlist/zoom.rs"]
mod tests;
