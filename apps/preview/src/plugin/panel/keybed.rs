//! A keybed along the foot of an instrument. Keys light while the channel plays their note.
//! It shows accepted note events and does not start notes itself.
use super::{sizing::KEYBED, window::PluginWindow};
use crate::{
    app::preview::{alpha, Preview},
    plugin::skin::glow,
    ui::theme::{mix, Theme},
};
use gpui::{prelude::*, *};

const OCTAVES: u8 = 7;
/// C1, so seven octaves end at B7.
const FIRST: u8 = 24;
const WHITES: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
/// Black keys as (semitone, boundary between white keys).
const BLACKS: [(u8, u8); 5] = [(1, 1), (3, 2), (6, 4), (8, 5), (10, 6)];

fn sounding(active: [u64; 2], pitch: u8) -> bool {
    active[usize::from(pitch / 64)] & (1 << (pitch % 64)) != 0
}

impl PluginWindow {
    pub(super) fn observe_notes(&mut self, owner: &Preview) -> bool {
        let next = if self.keybed() > 0. {
            owner
                .analysis
                .get(self.target.owner())
                .map_or([0; 2], |node| node.active)
        } else {
            [0; 2]
        };
        std::mem::replace(&mut self.sounding, next) != next
    }
}

pub(super) fn view(this: &PluginWindow) -> Option<Stateful<Div>> {
    if this.keybed() == 0. {
        return None;
    }
    let (t, active) = (this.screen_theme(), this.sounding);
    Some(
        div()
            .id("device-keybed")
            .h(px(KEYBED))
            .flex_shrink_0()
            .px(px(6.))
            .pt(px(4.))
            .tooltip(move |_, cx| crate::ui::controls::tip(t, "Notes playing on this channel", cx))
            .child(canvas(|_, _, _| {}, move |at, _, w, _| paint(at, active, t, w)).size_full()),
    )
}

fn paint(at: Bounds<Pixels>, active: [u64; 2], t: Theme, w: &mut Window) {
    let count = u16::from(OCTAVES) * 7;
    let step = at.size.width / f32::from(count);
    let foot = |r: f32| Corners {
        bottom_left: px(r),
        bottom_right: px(r),
        ..Default::default()
    };
    let shade = |top: u32, bottom: u32| {
        linear_gradient(
            180.,
            linear_color_stop(rgb(top), 0.),
            linear_color_stop(rgb(bottom), 1.),
        )
    };
    w.paint_quad(fill(at, rgb(0x050506)).corner_radii(px(4.)));
    for i in 0..count {
        let pitch = FIRST + (i / 7) as u8 * 12 + WHITES[usize::from(i % 7)];
        let key = Bounds::new(
            at.origin + point(step * f32::from(i) + px(0.5), px(2.)),
            size(step - px(1.), at.size.height - px(4.)),
        );
        let lit = sounding(active, pitch);
        let face = if lit {
            shade(mix(t.accent, 0xffffff, 0.25), t.accent)
        } else {
            shade(0xb9bcc2, 0xeceef1)
        };
        w.paint_quad(fill(key, face).corner_radii(foot(3.)));
        if lit {
            glow::pool(key.center(), f32::from(step) * 2.4, t.accent, 0.5, w);
        } else if i % 7 == 0 {
            // Every C carries a small mark, so octaves can be counted.
            let dot = Bounds::centered_at(
                point(key.center().x, key.bottom() - px(7.)),
                size(px(3.), px(3.)),
            );
            w.paint_quad(fill(dot, alpha(0x15171b, 0.45)).corner_radii(px(1.5)));
        }
    }
    for octave in 0..OCTAVES {
        for (semitone, edge) in BLACKS {
            let lit = sounding(active, FIRST + octave * 12 + semitone);
            let x = step * f32::from(octave * 7 + edge) - step * 0.3;
            let key = Bounds::new(
                at.origin + point(x, px(2.)),
                size(step * 0.6, at.size.height * 0.58),
            );
            let face = if lit {
                shade(mix(t.accent, 0x000000, 0.35), t.accent)
            } else {
                shade(0x3a3d44, 0x0b0c0e)
            };
            w.paint_quad(fill(key, face).corner_radii(foot(2.)));
            if lit {
                glow::pool(key.center(), f32::from(step) * 1.8, t.accent, 0.5, w);
            }
        }
    }
    // The keys disappear under the case.
    w.paint_quad(fill(
        Bounds::new(at.origin, size(at.size.width, px(7.))),
        linear_gradient(
            180.,
            linear_color_stop(alpha(0x000000, 0.65), 0.),
            linear_color_stop(alpha(0x000000, 0.), 1.),
        ),
    ));
}
