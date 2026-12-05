//! GPUI canvas rendering for the real-time spectrum analyzer.
use super::fft::{format_hz, hz_max, hz_to_note};
use super::spectrum::SpectrumState;
use super::Params;
use crate::app::preview::alpha;
use crate::plugin::panel::window::PluginWindow;
use crate::ui::tokens::font;
use gpui::{prelude::*, *};

pub struct Prepared {
    floor_db: f32,
    mode: i32,
    f_max: f64,
    header_left: String,
    primary: Vec<(f32, f32)>,
    secondary: Vec<(f32, f32)>,
    hold: Vec<(f32, f32)>,
}

pub fn prepare(
    state: Option<&SpectrumState>,
    p: &Params<'_>,
    sample_rate: f64,
    hover: Option<(f32, f32)>,
) -> Prepared {
    let floor_db = p.v("floorDb", -90.0) as f32;
    let tilt_db = p.v("tiltDb", 3.0);
    let mode = p.i("channelMode", 0);
    let peak_hold = p.b("peakHold", true);
    let f_min = 20.0_f64;
    let f_max = hz_max(sample_rate).max(40.0);

    let peak_text = state.and_then(SpectrumState::peak).map_or_else(
        || "Peak —".into(),
        |(hz, db)| format!("Peak {} ({}) · {:.1} dB", format_hz(hz), hz_to_note(hz), db),
    );
    let hover_text = hover.map_or_else(String::new, |(nx, ny)| {
        let hz = f_min * (f_max / f_min).powf(f64::from(nx.clamp(0.0, 1.0)));
        let db = -ny.clamp(0.0, 1.0) * (-floor_db);
        format!(
            " · Cursor {} ({}) · {:.1} dB",
            format_hz(hz),
            hz_to_note(hz),
            db
        )
    });

    let points_from = |bins: &[f32]| -> Vec<(f32, f32)> {
        let span = (-floor_db).max(12.0);
        let denom = (bins.len().max(2) - 1) as f32;
        bins.iter()
            .enumerate()
            .map(|(i, &raw)| {
                let x = i as f32 / denom;
                let hz = f_min * (f_max / f_min).powf(f64::from(x));
                let db = raw + (tilt_db * (hz / 1000.0).log2()) as f32;
                let y = ((-db).clamp(0.0, span) / span).clamp(0.0, 1.0);
                (x, y)
            })
            .collect()
    };

    Prepared {
        floor_db,
        mode,
        f_max,
        header_left: format!("{peak_text}{hover_text}"),
        primary: state
            .map(|s| points_from(s.primary_db()))
            .unwrap_or_default(),
        secondary: state
            .filter(|s| mode != 0 && s.has_secondary())
            .map(|s| points_from(s.secondary_db()))
            .unwrap_or_default(),
        hold: state
            .filter(|_| peak_hold)
            .map(|s| points_from(s.peak_hold_db()))
            .unwrap_or_default(),
    }
}

pub fn render(data: Prepared, this: &PluginWindow, cx: &mut Context<PluginWindow>) -> Div {
    let t = this.theme;
    let hover = this.visualizer_hover;
    let bounds_cell = this.visualizer_bounds.clone();
    let Prepared {
        floor_db,
        mode,
        f_max,
        header_left,
        primary,
        secondary,
        hold,
    } = data;

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(px(font::CAPTION))
                .font(crate::ui::theme::numeric_font(FontWeight::MEDIUM))
                .text_color(rgb(t.muted))
                .child(header_left)
                .child(match mode {
                    1 => "L (teal) / R (blue)",
                    2 => "Mid (teal) / Side (blue)",
                    _ => "Stereo sum",
                }),
        )
        .child(
            div()
                .id("visualizer-spectrum-canvas")
                .w_full()
                .h(px(270.0))
                .rounded_md()
                .bg(rgb(t.scope))
                .border_1()
                .border_color(rgb(t.border))
                .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                    let b = this.visualizer_bounds.get();
                    let at = plot_bounds(b);
                    if at.contains(&event.position) {
                        let nx = (f32::from(event.position.x - at.origin.x)
                            / f32::from(at.size.width).max(1.0))
                        .clamp(0.0, 1.0);
                        let ny = (f32::from(event.position.y - at.origin.y)
                            / f32::from(at.size.height).max(1.0))
                        .clamp(0.0, 1.0);
                        this.visualizer_hover = Some((nx, ny));
                    } else {
                        this.visualizer_hover = None;
                    }
                    cx.notify();
                }))
                .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                    if !*hovered && this.visualizer_hover.take().is_some() {
                        cx.notify();
                    }
                }))
                .child(
                    canvas(
                        move |bounds, _, _| {
                            bounds_cell.set(bounds);
                        },
                        move |bounds, _, window, cx| {
                            let at = plot_bounds(bounds);
                            paint_grid(at, bounds, f_max, floor_db, t, window, cx);
                            window.with_content_mask(Some(ContentMask { bounds: at }), |window| {
                                if !secondary.is_empty() {
                                    crate::plugin::plot::visuals::trace(
                                        at,
                                        secondary.iter().copied(),
                                        alpha(t.secondary, 0.85).into(),
                                        1.4,
                                        window,
                                    );
                                }
                                if !hold.is_empty() {
                                    crate::plugin::plot::visuals::trace(
                                        at,
                                        hold.iter().copied(),
                                        alpha(t.gold, 0.75).into(),
                                        1.2,
                                        window,
                                    );
                                }
                                if !primary.is_empty() {
                                    crate::plugin::plot::graph::paint::area(
                                        at,
                                        &primary,
                                        1.0,
                                        alpha(t.accent, 0.16).into(),
                                        window,
                                    );
                                    crate::plugin::plot::visuals::trace(
                                        at,
                                        primary.iter().copied(),
                                        rgb(t.accent).into(),
                                        2.0,
                                        window,
                                    );
                                }
                                if let Some((hx, hy)) = hover {
                                    let px_x = at.origin.x + at.size.width * hx;
                                    let px_y = at.origin.y + at.size.height * hy;
                                    window.paint_quad(fill(
                                        Bounds::new(
                                            point(px_x, at.origin.y),
                                            size(px(1.0), at.size.height),
                                        ),
                                        alpha(t.muted, 0.45),
                                    ));
                                    window.paint_quad(fill(
                                        Bounds::new(
                                            point(at.origin.x, px_y),
                                            size(at.size.width, px(1.0)),
                                        ),
                                        alpha(t.muted, 0.45),
                                    ));
                                }
                            });
                        },
                    )
                    .size_full(),
                ),
        )
}

fn plot_bounds(bounds: Bounds<Pixels>) -> Bounds<Pixels> {
    Bounds::new(
        bounds.origin + point(px(38.0), px(12.0)),
        size(
            (bounds.size.width - px(52.0)).max(px(1.0)),
            (bounds.size.height - px(34.0)).max(px(1.0)),
        ),
    )
}

fn paint_grid(
    at: Bounds<Pixels>,
    bounds: Bounds<Pixels>,
    f_max: f64,
    floor_db: f32,
    t: crate::ui::theme::Theme,
    window: &mut Window,
    cx: &mut App,
) {
    let ratio = (f_max / 20.0).ln().max(1e-6);
    for (hz, label) in [
        (20.0, "20"),
        (50.0, "50"),
        (100.0, "100"),
        (200.0, "200"),
        (500.0, "500"),
        (1000.0, "1k"),
        (2000.0, "2k"),
        (5000.0, "5k"),
        (10000.0, "10k"),
        (f_max, "20k"),
    ] {
        if hz > f_max * 1.001 {
            continue;
        }
        let x = ((hz / 20.0).ln() / ratio) as f32;
        let pos = at.origin + point(at.size.width * x, px(0.0));
        window.paint_quad(fill(
            Bounds::new(pos, size(px(1.0), at.size.height)),
            alpha(t.border, 0.45),
        ));
        crate::plugin::plot::graph::paint::text(
            label,
            pos + point(px(0.0), at.size.height + px(6.0)),
            t.muted,
            Some(bounds),
            window,
            cx,
        );
    }
    let span = (-floor_db).max(12.0);
    let step = if span <= 60.0 { 12.0 } else { 24.0 };
    let mut db = 0.0_f32;
    while db >= floor_db - 0.1 {
        let y = ((-db) / span).clamp(0.0, 1.0);
        let pos = at.origin + point(px(0.0), at.size.height * y);
        window.paint_quad(fill(
            Bounds::new(pos, size(at.size.width, px(1.0))),
            alpha(t.border, if db == 0.0 { 0.85 } else { 0.4 }),
        ));
        crate::plugin::plot::graph::paint::text(
            &format!("{db:.0}"),
            pos - point(px(32.0), px(6.0)),
            t.muted,
            None,
            window,
            cx,
        );
        db -= step;
    }
}
