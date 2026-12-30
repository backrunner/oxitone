use crate::{
    app::preview::{alpha, Preview},
    workspace::layout::{PanelLayout, DIVIDER, MIN_BROWSER, MIN_CODE},
    workspace::state::{Axis, Gesture},
};
use gpui::{prelude::*, *};

#[derive(Clone, Copy)]
pub enum Resize {
    Editor { height: f32, max: f32 },
    Split { width: f32, piano: f32 },
    Scopes { height: f32, max: f32 },
    Inspector { width: f32, max: f32 },
    Velocity { height: f32, max: f32 },
    Browser { width: f32 },
    Code { width: f32 },
    CodeTree { width: f32, max: f32 },
}
pub fn apply(this: &mut Preview, region: Resize, delta: Point<Pixels>) {
    let (x, y) = (f32::from(delta.x), f32::from(delta.y));
    match region {
        Resize::Browser { width } => {
            this.workspace.browser_width = (width + x).clamp(MIN_BROWSER, 360.)
        }
        Resize::Code { width } => this.code.width = (width - x).clamp(MIN_CODE, 960.),
        Resize::CodeTree { width, max } => this.code.tree.resize(width + x, max),
        Resize::Editor { height, max } => {
            this.workspace.editor_height = (height - y).clamp(220_f32.min(max), max)
        }
        Resize::Split { width, piano } => {
            let available = (width - DIVIDER).max(1.);
            this.workspace.piano_fraction =
                PanelLayout::new(width, 1000., 400., (piano + x) / available, None).piano
                    / available;
        }
        Resize::Scopes { height, max } => {
            this.workspace.scopes_height = (height - y).clamp(60., max.max(60.))
        }
        Resize::Inspector { width, max } => {
            this.workspace.inspector_width = (width - x).clamp(190., max.max(190.))
        }
        Resize::Velocity { height, max } => {
            this.piano.velocity_height = (height - y).clamp(36., max.max(36.))
        }
    }
}
pub fn divider(
    id: &'static str,
    axis: Axis,
    region: Resize,
    this: &Preview,
    cx: &mut Context<Preview>,
) -> Stateful<Div> {
    let theme = this.theme;
    let bounds = this.workspace.dividers.clone();
    div()
        .id(id)
        .relative()
        .flex_shrink_0()
        .bg(rgb(theme.bg))
        .map(|d| match axis {
            Axis::Vertical => d.h(px(DIVIDER)).w_full().cursor(CursorStyle::ResizeUpDown),
            Axis::Horizontal => d
                .w(px(DIVIDER))
                .h_full()
                .cursor(CursorStyle::ResizeLeftRight),
        })
        .rounded(px(3.))
        .hover(move |d| d.bg(alpha(theme.accent, 0.10)))
        .child(
            canvas(
                move |area, _, _| {
                    bounds.borrow_mut().insert(id, area);
                },
                move |area, _, window, _| {
                    // The gap itself separates the islands; a short grip marks it as movable.
                    let grip = match axis {
                        Axis::Vertical => size(px(36.), px(3.)),
                        Axis::Horizontal => size(px(3.), px(36.)),
                    };
                    let hot = area.contains(&window.mouse_position());
                    window.paint_quad(
                        fill(
                            Bounds::centered_at(area.center(), grip),
                            rgb(if hot {
                                theme.accent
                            } else {
                                theme.border_strong
                            }),
                        )
                        .corner_radii(px(1.5)),
                    );
                },
            )
            .absolute()
            .size_full(),
        )
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                this.workspace.gesture = Some(Gesture::Resize {
                    pointer: event.position,
                    region,
                });
                cx.stop_propagation();
                cx.notify();
            }),
        )
}
