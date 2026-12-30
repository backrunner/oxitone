//! Slow channel average and decaying peak on the same dBFS reference.
//! The drawing shares the dark glass, type and ink of the adjacent transfer plot.
use crate::{
    app::preview::alpha,
    plugin::{
        panel::levels::{decibels, Levels, FLOOR_DB},
        plot::graph::labels,
    },
    ui::{
        theme::{numeric_font, Theme},
        tokens::font,
    },
};
use gpui::{prelude::*, *};

const MARKS: [(f32, &str); 8] = [
    (-48., "−48"),
    (-30., "−30"),
    (-20., "−20"),
    (-14., "−14"),
    (-10., "−10"),
    (-6., "−6"),
    (-3., "−3"),
    (0., "0"),
];
const RED: f32 = -6.;

/// A mechanical scale opens up the last few decibels before full scale.
pub(super) fn deflection(db: f32) -> f32 {
    let volts = |db: f32| 10f32.powf(db / 34.);
    let (low, high) = (volts(FLOOR_DB), volts(1.5));
    ((volts(db) - low) / (high - low)).clamp(-0.02, 1.02)
}

fn reading(db: f32, floor: f32) -> String {
    if db <= floor {
        if floor == FLOOR_DB {
            "≤−48".into()
        } else {
            "−∞".into()
        }
    } else if db.abs() < 0.05 {
        "0.0".into()
    } else if db < 0. {
        format!("−{:.1}", -db)
    } else {
        format!("+{db:.1}")
    }
}

pub(super) fn readouts(levels: &Levels, t: Theme) -> Div {
    let peak = decibels(levels.hold[0].max(levels.hold[1]));
    let cell = |label: &'static str, db: f32, floor: f32, color: u32| {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .text_size(px(font::CAPTION))
                    .text_color(rgb(t.muted))
                    .child(label),
            )
            .child(
                div()
                    .font(numeric_font(FontWeight::SEMIBOLD))
                    .text_size(px(17.))
                    .text_color(rgb(if db >= 0. { t.danger } else { color }))
                    .child(reading(db, floor)),
            )
    };
    div()
        .flex()
        .w_full()
        .items_center()
        .h(px(46.))
        .flex_shrink_0()
        .border_t_1()
        .border_color(rgb(t.border))
        .child(if peak <= -120. && levels.needle <= FLOOR_DB {
            cell("Average", -120., -120., t.accent)
        } else {
            cell("Average", levels.needle, FLOOR_DB, t.accent)
        })
        .child(div().h(px(24.)).w(px(1.)).bg(rgb(t.border)))
        .child(cell("Peak hold", peak, -120., t.text))
}

struct Scale {
    pivot: Point<Pixels>,
    radius: f32,
    half: f32,
}

impl Scale {
    fn new(at: Bounds<Pixels>) -> Self {
        let width = f32::from(at.size.width);
        let height = f32::from(at.size.height).min(width * 0.68);
        let radius = (height - 42.).max(24.);
        let half = ((width * 0.5 - 14.) / (radius + 18.))
            .clamp(0.1, 0.88)
            .asin();
        Self {
            pivot: at.center() + point(px(0.), px(height * 0.5 - 15.)),
            radius,
            half,
        }
    }

    fn spot(&self, value: f32, offset: f32) -> Point<Pixels> {
        let angle = (value - 0.5) * 2. * self.half;
        let r = self.radius + offset;
        self.pivot + point(px(angle.sin() * r), px(-angle.cos() * r))
    }

    fn arc(&self, from: f32, to: f32, offset: f32, width: f32, color: Rgba, w: &mut Window) {
        if to <= from {
            return;
        }
        let mut path = PathBuilder::stroke(px(width));
        path.move_to(self.spot(from, offset));
        for i in 1..=48 {
            path.line_to(self.spot(from + (to - from) * i as f32 / 48., offset));
        }
        if let Ok(path) = path.build() {
            w.paint_path(path, color);
        }
    }

    fn marks(&self, at: Bounds<Pixels>, t: Theme, w: &mut Window, cx: &mut App) {
        let mut next = at.right() + px(26.);
        for &(db, label) in MARKS.iter().rev() {
            let v = deflection(db);
            let color = if db >= RED { t.danger } else { t.text };
            let mut ticks = PathBuilder::stroke(px(1.35));
            ticks.move_to(self.spot(v, 1.));
            ticks.line_to(self.spot(v, 8.));
            if let Ok(path) = ticks.build() {
                w.paint_path(path, rgb(color));
            }
            let p = self.spot(v, 18.);
            if next - p.x >= px(25.) {
                labels::text(label, p - point(px(0.), px(6.)), color, Some(at), w, cx);
                next = p.x;
            }
        }
        let mut minor = PathBuilder::stroke(px(1.));
        for pair in MARKS.windows(2) {
            let (a, b) = (deflection(pair[0].0), deflection(pair[1].0));
            let steps = ((b - a) * self.half * self.radius / 3.).clamp(1., 5.) as usize;
            for i in 1..steps {
                let v = a + (b - a) * i as f32 / steps as f32;
                minor.move_to(self.spot(v, 1.));
                minor.line_to(self.spot(v, 4.));
            }
        }
        if let Ok(ticks) = minor.build() {
            w.paint_path(ticks, rgb(t.faint));
        }
    }
}

pub(super) fn paint(at: Bounds<Pixels>, level: f32, t: Theme, w: &mut Window, cx: &mut App) {
    let scale = Scale::new(at);
    let v = deflection(level);
    let red = deflection(RED);
    w.with_content_mask(Some(ContentMask { bounds: at }), |w| {
        scale.arc(0., red, 0., 1.4, rgb(t.faint), w);
        scale.arc(red, 1., 0., 2.6, rgb(t.danger), w);
        scale.arc(0., 1., -8., 4., alpha(t.muted, 0.16), w);
        scale.arc(0., v.min(red), -8., 4., rgb(t.accent), w);
        scale.arc(red, v.min(1.), -8., 4., rgb(t.danger), w);
        scale.marks(at, t, w, cx);
        let ink = if level >= RED { t.danger } else { t.accent };
        let mut needle = PathBuilder::stroke(px(2.));
        needle.move_to(scale.pivot);
        needle.line_to(scale.spot(v, 4.));
        if let Ok(line) = needle.build() {
            w.paint_path(line, rgb(ink));
        }
        for (radius, color) in [(10., t.faint), (9., t.inset), (3., ink)] {
            let r = px(radius);
            let dot = Bounds::centered_at(scale.pivot, size(r * 2., r * 2.));
            w.paint_quad(fill(dot, rgb(color)).corner_radii(r));
        }
    });
}

#[cfg(test)]
#[path = "../../../../tests/unit/plugin/plot/needle.rs"]
mod tests;
