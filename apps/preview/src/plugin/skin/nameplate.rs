//! Product badge, wordmark and output ladder at the head of a bundled device.
use super::{identity::Identity, mark::mark};
use crate::{
    app::preview::alpha,
    plugin::panel::{
        levels::{decibels, Column, FLOOR_DB},
        window::PluginWindow,
    },
    ui::{
        theme::{numeric_font, Theme},
        tokens::font,
    },
};
use gpui::{prelude::*, *};

pub(crate) const HEIGHT: f32 = 48.;
/// The ladder and its trace need this much width beside host controls and page tabs.
const SCOPE_WIDTH: f32 = 900.;

/// Keep the complete name on one line. Usage descriptions live in the browser.
pub(crate) fn brand(this: &PluginWindow, identity: Identity, t: Theme) -> Div {
    let name = this
        .details
        .as_ref()
        .map_or_else(String::new, |d| d.name.to_uppercase());
    let long = name.chars().count() > 12;
    let face = if long {
        "Avenir Next Condensed"
    } else {
        "Avenir Next"
    };
    let height = if long { 17. } else { 19. };
    div()
        .flex()
        .items_center()
        .flex_shrink_0()
        .pl(px(7.))
        .pr(px(13.))
        .gap(px(9.))
        .child(mark(identity.mark, t.accent, 30.))
        .child(
            div()
                .font_family(face)
                .font_weight(FontWeight::BOLD)
                .text_size(px(height))
                .line_height(px(24.))
                .text_color(rgb(t.text))
                .whitespace_nowrap()
                .child(name),
        )
}

pub(crate) fn shows_output(this: &PluginWindow) -> bool {
    this.width >= SCOPE_WIDTH
        || (this.width >= 750.
            && this.single_page()
            && this.device != crate::plugin::appearance::Device::Monitor)
}

/// Stereo trace and segmented peak ladder of the channel or bus that owns this device.
pub(crate) fn output(this: &PluginWindow, identity: Identity) -> Option<Stateful<Div>> {
    let scope_visible = this.width >= SCOPE_WIDTH;
    if !shows_output(this) {
        return None;
    }
    let glass = this.screen_theme();
    let levels = &this.levels;
    let (peak, hold, wave) = (levels.peak, levels.hold, levels.wave);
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
            .w(px(if scope_visible { 188. } else { 118. }))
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
            .when(scope_visible, |d| {
                d.child(
                    canvas(
                        |_, _, _| {},
                        move |at, _, w, _| {
                            scope(wave.as_ref().map_or(&[][..], |s| &s[..]), at, identity, w)
                        },
                    )
                    .w(px(48.))
                    .h_full(),
                )
            })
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

fn scope(wave: &[Column], at: Bounds<Pixels>, identity: Identity, w: &mut Window) {
    let mid = at.center().y;
    w.paint_quad(fill(
        Bounds::new(point(at.left(), mid), size(at.size.width, px(1.))),
        alpha(identity.accent, 0.25),
    ));
    if wave.len() < 2 {
        return;
    }
    let reach = at.size.height * 0.40;
    let step = at.size.width / wave.len() as f32;
    let points: Vec<_> = wave
        .iter()
        .enumerate()
        .map(|(i, bin)| {
            let x = step * i as f32;
            if bin.high > bin.low {
                w.paint_quad(fill(
                    Bounds::new(
                        point(at.left() + x, mid - reach * bin.high),
                        size(step, reach * (bin.high - bin.low)),
                    ),
                    alpha(identity.accent, 0.48),
                ));
            }
            ((i as f32 + 0.5) / wave.len() as f32, 0.5 - 0.4 * bin.mean)
        })
        .collect();
    crate::plugin::plot::signal::series(at, &points, rgb(identity.accent), 1.1, None, w);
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
