//! Recessed display glass. The bezel is an element, so its content keeps normal layout and input.
use super::{glow, identity::Identity};
use crate::{app::preview::alpha, ui::tokens::radius};
use gpui::{prelude::*, *};

/// An empty display. Children are laid out on top of the glass.
pub(crate) fn screen(identity: Identity, glass: u32, dark: bool) -> Div {
    let corner = px(radius::LG);
    div()
        .relative()
        .rounded(corner)
        .overflow_hidden()
        .bg(rgb(glass))
        .border_1()
        .border_color(rgb(if dark { 0x000000 } else { 0x2a2e36 }))
        // The lower lip of the cut-out catches the light.
        .shadow(vec![BoxShadow {
            color: alpha(0xffffff, if dark { 0.10 } else { 0.85 }).into(),
            offset: point(px(0.), px(1.)),
            blur_radius: px(0.),
            spread_radius: px(0.),
            inset: false,
        }])
        .child(
            canvas(
                |_, _, _| {},
                move |at, _, w, _| {
                    let width = f32::from(at.size.width);
                    w.with_content_mask(Some(ContentMask { bounds: at }), |w| {
                        let floor = at.origin + point(at.size.width * 0.5, at.size.height);
                        glow::pool(floor, width * 0.46, identity.accent, 0.13, w);
                    });
                    w.paint_inset_shadows(
                        at,
                        Corners::all(corner),
                        &[BoxShadow {
                            color: alpha(0x000000, 0.75).into(),
                            offset: point(px(0.), px(2.)),
                            blur_radius: px(9.),
                            spread_radius: px(0.),
                            inset: true,
                        }],
                    );
                },
            )
            .absolute()
            .inset_0()
            .size_full(),
        )
}
