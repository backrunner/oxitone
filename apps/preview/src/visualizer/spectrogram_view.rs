//! GPUI heatmap rendering for the rolling 2D waterfall spectrogram.
use super::fft::{format_hz, hz_max, hz_to_note};
use super::spectrogram::{SpectrogramState, BANDS, COLUMNS};
use super::Params;
use crate::app::preview::alpha;
use crate::plugin::panel::window::PluginWindow;
use crate::ui::tokens::font;
use gpui::{prelude::*, *};

pub struct Prepared {
    floor_db: f32,
    tilt_db: f64,
    palette: i32,
    f_max: f64,
    span: f32,
    columns: Vec<Vec<f32>>,
    tilt_offsets: Vec<f32>,
    hover_text: String,
}

pub fn prepare(
    state: Option<&SpectrogramState>,
    p: &Params<'_>,
    sample_rate: f64,
    hover: Option<(f32, f32)>,
) -> Prepared {
    let floor_db = p.v("floorDb", -84.0) as f32;
    let tilt_db = p.v("tiltDb", 3.0);
    let palette = p.i("palette", 0);
    let f_min = 20.0_f64;
    let f_max = hz_max(sample_rate).max(40.0);
    let span = (-floor_db).max(12.0);
    let columns = state
        .map(SpectrogramState::columns_cloned)
        .unwrap_or_default();
    let tilt_offsets: Vec<f32> = (0..BANDS)
        .map(|b| {
            let hz = f_min * (f_max / f_min).powf(b as f64 / (BANDS - 1) as f64);
            (tilt_db * (hz / 1000.0).log2()) as f32
        })
        .collect();
    let hover_text = hover.map_or_else(
        || "Time → · Log Frequency ↑".into(),
        |(_, ny)| {
            let hz = f_min * (f_max / f_min).powf(f64::from((1.0 - ny).clamp(0.0, 1.0)));
            format!("Cursor {} ({})", format_hz(hz), hz_to_note(hz))
        },
    );
    Prepared {
        floor_db,
        tilt_db,
        palette,
        f_max,
        span,
        columns,
        tilt_offsets,
        hover_text,
    }
}

pub fn render(data: Prepared, this: &PluginWindow, cx: &mut Context<PluginWindow>) -> Div {
    let t = this.theme;
    let hover = this.visualizer_hover;
    let bounds_cell = this.visualizer_bounds.clone();
    let Prepared {
        floor_db,
        tilt_db,
        palette,
        f_max,
        span,
        columns,
        tilt_offsets,
        hover_text,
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
                .child(hover_text)
                .child(format!(
                    "Floor {floor_db:.0} dB · Tilt {tilt_db:+.1} dB/oct"
                )),
        )
        .child(
            div()
                .id("visualizer-spectrogram-canvas")
                .w_full()
                .h(px(260.0))
                .rounded_md()
                .bg(rgb(t.scope))
                .border_1()
                .border_color(rgb(t.border))
                .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                    let at = plot_bounds(this.visualizer_bounds.get());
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
                            paint_axis(at, f_max, t, window, cx);
                            window.with_content_mask(Some(ContentMask { bounds: at }), |window| {
                                let col_w = at.size.width / COLUMNS as f32;
                                let band_h = at.size.height / BANDS as f32;
                                let start_col = COLUMNS.saturating_sub(columns.len());
                                for (idx, col) in columns.iter().enumerate() {
                                    let x = at.origin.x + col_w * (start_col + idx) as f32;
                                    for (b, &raw) in col.iter().enumerate() {
                                        let db = raw + tilt_offsets[b];
                                        let norm = ((db - floor_db) / span).clamp(0.0, 1.0);
                                        if norm <= 0.02 {
                                            continue;
                                        }
                                        let y = at.origin.y + band_h * (BANDS - 1 - b) as f32;
                                        window.paint_quad(fill(
                                            Bounds::new(
                                                point(x, y),
                                                size(col_w + px(0.5), band_h + px(0.5)),
                                            ),
                                            rgb(heat_color(norm, palette, t.dark)),
                                        ));
                                    }
                                }
                                if let Some((_, hy)) = hover {
                                    window.paint_quad(fill(
                                        Bounds::new(
                                            point(at.origin.x, at.origin.y + at.size.height * hy),
                                            size(at.size.width, px(1.0)),
                                        ),
                                        alpha(t.text, 0.5),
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
        bounds.origin + point(px(38.0), px(10.0)),
        size(
            (bounds.size.width - px(48.0)).max(px(1.0)),
            (bounds.size.height - px(20.0)).max(px(1.0)),
        ),
    )
}

fn paint_axis(
    at: Bounds<Pixels>,
    f_max: f64,
    t: crate::ui::theme::Theme,
    window: &mut Window,
    cx: &mut App,
) {
    let ratio = (f_max / 20.0).ln().max(1e-6);
    for (hz, label) in [
        (50.0, "50"),
        (100.0, "100"),
        (500.0, "500"),
        (1000.0, "1k"),
        (5000.0, "5k"),
        (10000.0, "10k"),
    ] {
        if hz > f_max {
            continue;
        }
        let y = 1.0 - ((hz / 20.0).ln() / ratio) as f32;
        let pos = at.origin + point(px(0.0), at.size.height * y);
        window.paint_quad(fill(
            Bounds::new(pos, size(at.size.width, px(1.0))),
            alpha(t.border, 0.35),
        ));
        crate::plugin::plot::graph::paint::text(
            label,
            pos - point(px(32.0), px(6.0)),
            t.muted,
            None,
            window,
            cx,
        );
    }
}

fn heat_color(u: f32, palette: i32, dark: bool) -> u32 {
    let stops: &[u32] = match palette {
        1 => &[0x0d1b2a, 0x1b4965, 0x2a9d8f, 0x69c7b8, 0xe8faf6],
        2 => {
            if dark {
                &[0x121417, 0x3b424d, 0x7c8796, 0xc3cbd4, 0xf5f7fa]
            } else {
                &[0xf0f3f7, 0xbec7d4, 0x7a8596, 0x3a4352, 0x11151c]
            }
        }
        _ => &[0x140b24, 0x5c186e, 0xb8365b, 0xee7b30, 0xf8e16c],
    };
    let scaled = u.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
    let idx = (scaled.floor() as usize).min(stops.len() - 2);
    crate::ui::theme::mix(stops[idx], stops[idx + 1], scaled - idx as f32)
}
