//! The grid and zoom menus are anchored outside the scrolling piano toolbar.
use crate::{
    app::preview::Preview,
    piano::layout::Snap,
    ui::icons::{icon, Icon},
};
use gpui::{prelude::*, *};

#[derive(Clone, Copy)]
pub enum ToolMenu {
    Grid(Point<Pixels>),
    Zoom,
}

impl ToolMenu {
    pub fn view(self, this: &Preview, cx: &mut Context<Preview>) -> impl IntoElement {
        let surface = this
            .theme
            .surface()
            .id("piano-tool-menu")
            .occlude()
            .p_1()
            .flex()
            .flex_col()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.piano.tool_menu = None;
                cx.notify();
                cx.stop_propagation();
            }));
        let (position, content) = match self {
            Self::Grid(at) => (at, grid_choices(surface.w(px(148.)), this, cx)),
            Self::Zoom => {
                let button = this.piano.zoom_button.get();
                (
                    button.bottom_left() + point(px(0.), px(4.)),
                    surface.child(zoom_controls(this, cx)),
                )
            }
        };
        deferred(
            anchored()
                .position(position)
                .snap_to_window_with_margin(px(8.))
                .child(content),
        )
        .with_priority(1)
    }
}

fn grid_choices(
    mut menu: Stateful<Div>,
    this: &Preview,
    cx: &mut Context<Preview>,
) -> Stateful<Div> {
    let t = this.theme;
    for (index, snap) in [
        Snap::Bar,
        Snap::Beat,
        Snap::Half,
        Snap::Quarter,
        Snap::Eighth,
        Snap::Free,
    ]
    .into_iter()
    .enumerate()
    {
        let selected = this.piano.snap == snap;
        menu = menu.child(
            t.tool(format!("snap-value-{index}"), snap.label(), selected)
                .justify_between()
                .when(selected, |d| d.child(icon(Icon::Check, t.accent)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.piano.snap = snap;
                    this.piano.tool_menu = None;
                    this.piano_focus.focus(window, cx);
                    cx.notify();
                    cx.stop_propagation();
                })),
        );
    }
    menu
}

pub(super) fn zoom_button(this: &Preview, cx: &mut Context<Preview>) -> Stateful<Div> {
    let bounds = this.piano.zoom_button.clone();
    this.theme
        .ghost("piano-zoom", "Zoom")
        .relative()
        .px_1()
        .gap_1()
        .child(icon(Icon::ChevronDown, this.theme.muted))
        .child(
            canvas(move |area, _, _| bounds.set(area), |_, _, _, _| {})
                .absolute()
                .size_full(),
        )
        .on_click(cx.listener(|this, _, window, cx| {
            this.piano.tool_menu = Some(ToolMenu::Zoom);
            this.piano_focus.focus(window, cx);
            cx.notify();
        }))
}

/// Use the same controls in the popover and the full-width toolbar.
pub(super) fn zoom_controls(this: &Preview, cx: &mut Context<Preview>) -> Div {
    let t = this.theme;
    let mut zoom = t.tool_group().child(
        t.icon_button("piano-fit", Icon::Fit, "Fit notes · F")
            .on_click(cx.listener(|this, _, _, cx| {
                this.piano.fit();
                cx.notify();
            })),
    );
    for (id, icon, tip, horizontal, vertical) in [
        ("piano-out", Icon::Minus, "Zoom out · −", 0.8, 1.),
        ("piano-in", Icon::Plus, "Zoom in · +", 1.25, 1.),
        (
            "piano-keys-out",
            Icon::PitchOut,
            "Reduce key height",
            1.,
            0.8,
        ),
        (
            "piano-keys-in",
            Icon::PitchIn,
            "Increase key height",
            1.,
            1.25,
        ),
    ] {
        zoom = zoom.child(t.icon_button(id, icon, tip).on_click(cx.listener(
            move |this, _, _, cx| {
                this.zoom_piano(horizontal, vertical);
                cx.notify();
            },
        )));
    }
    zoom
}
