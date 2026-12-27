//! Product badge, wordmark and output ladder at the head of a bundled device.
use super::{glow, identity::Finish, identity::Identity};
use crate::{
    app::preview::alpha,
    plugin::panel::{
        levels::{decibels, FLOOR_DB},
        window::PluginWindow,
    },
    ui::{
        theme::{mix, numeric_font, Theme},
        tokens::font,
    },
};
use gpui::{prelude::*, *};

pub(crate) const HEIGHT: f32 = 48.;
const BADGE: f32 = 30.;
/// The ladder and its trace need this much width beside host controls and page tabs.
const METERED: f32 = 900.;

/// Lit badge, name and purpose. The window title keeps the channel and slot.
pub(crate) fn brand(this: &PluginWindow, identity: Identity, t: Theme) -> Div {
    let name = this
        .details
        .as_ref()
        .map_or_else(String::new, |d| d.name.clone());
    let device = this.device;
    let paged = this.panel.as_ref().is_some_and(|p| p.pages.len() > 1);
    let rack = identity.finish == Finish::Steel;
    div()
        .flex()
        .items_center()
        .flex_shrink_0()
        .gap(px(10.))
        .pl(px(6.))
        .pr_2()
        .when(rack, |d| d.child(rivet(0.9)))
        .child(badge(device, identity, BADGE))
        .child(
            div()
                .flex()
                .flex_col()
                .max_w(px(if paged { 150. } else { 208. }))
                .child(
                    div()
                        .text_size(px(16.))
                        .line_height(px(19.))
                        .font_weight(FontWeight::BOLD)
                        .whitespace_nowrap()
                        .child(name),
                )
                .child(
                    div()
                        .text_size(px(font::CAPTION))
                        .line_height(px(13.))
                        .text_color(rgb(t.muted))
                        .truncate()
                        .child(identity.tagline),
                ),
        )
}

/// The device pictogram on a backlit key, also used in the plugin library.
pub(crate) fn badge(
    device: crate::plugin::appearance::Device,
    identity: Identity,
    side: f32,
) -> Div {
    let ink = mix(identity.accent, 0x05060a, 0.88);
    div()
        .size(px(side))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(side * 0.26))
        .bg(linear_gradient(
            145.,
            linear_color_stop(rgb(mix(identity.accent, 0xffffff, 0.12)), 0.),
            linear_color_stop(rgb(mix(identity.accent, identity.second, 0.78)), 1.),
        ))
        .shadow(vec![
            BoxShadow {
                color: alpha(identity.accent, 0.32).into(),
                offset: point(px(0.), px(0.)),
                blur_radius: px(side * 0.4),
                spread_radius: px(0.),
                inset: false,
            },
            BoxShadow {
                color: alpha(0xffffff, 0.45).into(),
                offset: point(px(0.), px(1.)),
                blur_radius: px(0.),
                spread_radius: px(0.),
                inset: true,
            },
        ])
        .child(device.glyph(ink, side * 0.6))
}

pub(crate) fn rivet(angle: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |at, _, w, _| super::faceplate::screw(at.center(), angle, w),
    )
    .size(px(12.))
    .flex_shrink_0()
}

/// Stereo trace and segmented peak ladder of the channel or bus that owns this device.
pub(crate) fn output(this: &PluginWindow, identity: Identity) -> Option<Stateful<Div>> {
    if this.width < METERED {
        return None;
    }
    let glass = this.screen_theme();
    let levels = &this.levels;
    let (peak, hold, wave) = (levels.peak, levels.hold, levels.wave.clone());
    let loudest = decibels(hold[0].max(hold[1]));
    let text = if loudest <= FLOOR_DB {
        "−∞".into()
    } else {
        format!("{loudest:.1}")
    };
    let owner = this.output_label();
    Some(
        super::screen::screen(identity, glass.scope, this.theme.dark)
            .id("device-output")
            .h(px(32.))
            .w(px(188.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .rounded(px(5.))
            .tooltip(move |_, cx| {
                crate::ui::controls::tip(
                    glass,
                    format!("{owner} peak, after all inserts · dBFS"),
                    cx,
                )
            })
            .child(
                canvas(
                    |_, _, _| {},
                    move |at, _, w, _| scope(&wave, at, identity, w),
                )
                .w(px(48.))
                .h_full(),
            )
            .child(
                canvas(
                    |_, _, _| {},
                    move |at, _, w, _| ladder(peak, hold, at, glass, w),
                )
                .flex_1()
                .h(px(13.)),
            )
            .child(
                div()
                    .w(px(30.))
                    .text_right()
                    .font(numeric_font(FontWeight::SEMIBOLD))
                    .text_size(px(font::CAPTION))
                    .text_color(rgb(if loudest >= 0. {
                        glass.danger
                    } else {
                        glass.text
                    }))
                    .child(text),
            ),
    )
}

fn scope(wave: &[[f32; 2]], at: Bounds<Pixels>, identity: Identity, w: &mut Window) {
    let mid = at.center().y;
    w.paint_quad(fill(
        Bounds::new(point(at.left(), mid), size(at.size.width, px(1.))),
        alpha(identity.accent, 0.25),
    ));
    if wave.len() < 2 {
        return;
    }
    let reach = at.size.height * 0.40;
    let count = 48.min(wave.len());
    let points: Vec<_> = (0..count)
        .map(|i| {
            let frame = wave[i * (wave.len() - 1) / (count - 1)];
            let value = ((frame[0] + frame[1]) * 0.5).clamp(-1., 1.);
            point(
                at.left() + at.size.width * (i as f32 / (count - 1) as f32),
                mid - reach * value,
            )
        })
        .collect();
    glow::beam(&points, identity.accent, 1.1, w);
}

fn ladder(peak: [f32; 2], hold: [f32; 2], at: Bounds<Pixels>, t: Theme, w: &mut Window) {
    const SEGMENTS: usize = 20;
    let step = at.size.width / SEGMENTS as f32;
    let place = |linear: f32| (decibels(linear) - FLOOR_DB) / -FLOOR_DB * SEGMENTS as f32;
    for (channel, (peak, hold)) in peak.into_iter().zip(hold).enumerate() {
        let (lit, held) = (place(peak), place(hold));
        for i in 0..SEGMENTS {
            // Segments are 2.4 dB: amber begins at −9.6 and red at −2.4 dBFS.
            let color = match i {
                19.. => t.danger,
                16.. => t.gold,
                _ => t.accent,
            };
            let on = (i as f32) < lit || (held > 0. && held.ceil() as usize == i + 1);
            w.paint_quad(
                fill(
                    Bounds::new(
                        at.origin + point(step * i as f32, px(channel as f32 * 7.)),
                        size(step - px(1.2), px(5.)),
                    ),
                    alpha(color, if on { 1. } else { 0.13 }),
                )
                .corner_radii(px(1.)),
            );
        }
    }
}
