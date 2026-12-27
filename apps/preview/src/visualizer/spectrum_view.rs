//! Calibrated log-frequency analyzer. Tilt only affects pixel placement, never the raw peak.
use super::{
    fft::{format_hz, hz_to_note},
    frequency_axis::{crosshair, Frequency},
    plot_area::{key, readings, PlotArea},
    spectrum::SpectrumState,
    Params,
};
use crate::{
    app::preview::alpha,
    plugin::{
        panel::window::PluginWindow,
        plot::{
            graph::{
                labels::text,
                paint::{area, light},
            },
            visuals::{beam, trace},
        },
    },
    ui::theme::Theme,
};
use gpui::{prelude::*, *};

const PLOT: PlotArea = PlotArea {
    left: 38.,
    top: 14.,
    right: 12.,
    bottom: 28.,
};

pub fn view(
    state: Option<&SpectrumState>,
    p: &Params<'_>,
    sample_rate: f64,
    this: &PluginWindow,
    cx: &Context<PluginWindow>,
) -> Div {
    let t = this.screen_theme();
    let hover = this.visualizer_hover;
    let span = (-p.v("floorDb", -90.) as f32).max(12.);
    let freq = Frequency::new(sample_rate, p.v("tiltDb", 3.));
    let requested = p.i("channelMode", 0);
    // During Freeze a change of mode cannot relabel a trace captured in another mode.
    let mode = state
        .and_then(SpectrumState::displayed_mode)
        .unwrap_or(requested);
    let main = match mode {
        1 => "L",
        2 => "Mid",
        _ => "Sum",
    };
    let hold = p.b("peakHold", true);
    let peak = state.and_then(SpectrumState::peak);
    let legend = div()
        .flex()
        .items_center()
        .gap_3()
        .child(key(main, t.accent))
        .when(mode != 0, |d| {
            d.child(key(if mode == 1 { "R" } else { "Side" }, t.secondary))
        })
        .when(hold, |d| d.child(key("Hold", t.gold)));
    let compact = this.width < 570.;
    let readout = if let Some((x, y)) = hover {
        let hz = freq.hz(x);
        let db = -y * span - freq.offset(hz);
        reading(if compact { "" } else { "Cursor" }, hz, db)
    } else if let Some((hz, db)) = peak {
        let label = match mode {
            1 => "L peak",
            2 => "Mid peak",
            _ => "Peak",
        };
        reading(label, hz, db)
    } else {
        "Peak  —".to_owned()
    };
    let points = |bins: &[f32]| -> Vec<_> {
        let denom = (bins.len().max(2) - 1) as f32;
        bins.iter()
            .enumerate()
            .map(|(i, &raw)| {
                let x = i as f32 / denom;
                let db = raw + freq.offset(freq.hz(x));
                (x, (-db / span).clamp(0., 1.))
            })
            .collect()
    };
    let primary = state.map(|s| points(s.primary_db())).unwrap_or_default();
    let secondary = state.map(|s| points(s.secondary_db())).unwrap_or_default();
    let held = state
        .filter(|_| hold)
        .map(|s| points(s.peak_hold_db()))
        .unwrap_or_default();
    div()
        .w_full()
        .flex_grow(1.)
        .flex()
        .flex_col()
        .child(readings(t).child(readout).child(legend))
        .child(PLOT.interactive(
            "visualizer-spectrum-canvas",
            this.plot_height(270., 207.),
            this,
            cx,
            move |at, w, cx| {
                freq.axis(at, false, t, w, cx);
                scale(at, span, t, w, cx);
                w.with_content_mask(Some(ContentMask { bounds: at }), |w| {
                    if !primary.is_empty() {
                        area(at, &primary, 1., light(t.accent, 0.34, 1.), w);
                    }
                    for (line, color, weight) in [
                        (&secondary, t.secondary, 1.45),
                        (&held, t.gold, 1.),
                        (&primary, t.accent, 1.55),
                    ] {
                        if line.is_empty() {
                            continue;
                        }
                        if color == t.accent {
                            beam(at, line.iter().copied(), color, weight, w);
                        } else {
                            trace(at, line.iter().copied(), rgb(color).into(), weight, w);
                        }
                    }
                    if let Some(hover) = hover {
                        crosshair(at, hover, t.text, w);
                    } else if let Some(x) = peak.and_then(|(hz, _)| freq.position(hz)) {
                        let p = at.origin + point(at.size.width * x, px(0.));
                        w.paint_quad(fill(
                            Bounds::new(p, size(px(1.), at.size.height)),
                            alpha(t.accent, 0.43),
                        ));
                        w.paint_quad(fill(
                            Bounds::new(p - point(px(3.), px(0.)), size(px(7.), px(3.))),
                            rgb(t.accent),
                        ));
                    }
                });
            },
        ))
}

fn reading(label: &str, hz: f64, db: f32) -> String {
    format!(
        "{label}  {}  {}   {db:.1} dBFS",
        format_hz(hz),
        hz_to_note(hz)
    )
}

fn scale(at: Bounds<Pixels>, span: f32, t: Theme, w: &mut Window, cx: &mut App) {
    let step = if at.size.height * (6. / span) >= px(19.) {
        6
    } else {
        12
    };
    let mut last = -20.;
    for db in (0..span.ceil() as i32).step_by(3) {
        let y = at.size.height * (db as f32 / span);
        let named = db % step == 0 && f32::from(y) - last > 16. && at.size.height - y > px(16.);
        let pos = at.origin + point(px(0.), y);
        w.paint_quad(fill(
            Bounds::new(pos, size(at.size.width, px(1.))),
            alpha(t.border, if named { 0.58 } else { 0.21 }),
        ));
        if named {
            text(
                &(-db).to_string(),
                pos - point(px(32.), px(6.)),
                t.muted,
                None,
                w,
                cx,
            );
            last = y.into();
        }
    }
    text(
        &format!("{:.0}", -span),
        at.bottom_left() - point(px(32.), px(6.)),
        t.muted,
        None,
        w,
        cx,
    );
}
