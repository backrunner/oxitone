//! GPUI canvas rendering for the real-time oscilloscope waveform analyzer.
use super::oscilloscope::OscilloscopeState;
use super::Params;
use crate::app::preview::alpha;
use crate::plugin::panel::window::PluginWindow;
use crate::ui::tokens::font;
use gpui::{prelude::*, *};

const ENVELOPE_COLS: usize = 256;

pub fn view(
    state: Option<&OscilloscopeState>,
    p: &Params<'_>,
    sample_rate: f64,
    bpm: f64,
    this: &PluginWindow,
) -> Div {
    let t = this.theme;
    let sync_mode = p.i("syncMode", 0);
    let channel_mode = p.i("channelMode", 0);
    let gain_lin = 10.0_f32.powf(p.v("gainDb", 0.0) as f32 / 20.0);
    let trigger = p.v("triggerLevel", 0.0) as f32;
    let window_ms = p.v("windowMs", 25.0);
    let window_beats = p.v("windowBeats", 1.0);
    let span_seconds = if sync_mode == 2 {
        window_beats * 60.0 / bpm.max(20.0)
    } else {
        window_ms * 0.001
    };
    let win_frames = (span_seconds * sample_rate).round().max(32.0) as usize;
    let frames = state
        .map(|s| s.window_slice(sync_mode, win_frames, trigger, channel_mode))
        .unwrap_or_default();

    let (peak_db, rms_db, dc) = state.map_or((f32::NEG_INFINITY, f32::NEG_INFINITY, 0.0), |s| {
        let db = |v: f32| {
            if v > 1e-6 {
                20.0 * v.log10()
            } else {
                f32::NEG_INFINITY
            }
        };
        (db(s.peak()), db(s.rms()), s.dc())
    });
    let fmt_db = |db: f32| {
        if db.is_finite() {
            format!("{db:.1} dBFS")
        } else {
            "−∞ dBFS".into()
        }
    };
    let window_label = if sync_mode == 2 {
        format!("{window_beats:.3} beats ({:.1} ms)", span_seconds * 1000.0)
    } else {
        format!("{window_ms:.1} ms")
    };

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
                .child(format!(
                    "Peak {} · RMS {} · DC {:+.4}",
                    fmt_db(peak_db),
                    fmt_db(rms_db),
                    dc
                ))
                .child(window_label),
        )
        .child(
            div()
                .w_full()
                .h(px(260.0))
                .rounded_md()
                .bg(rgb(t.scope))
                .border_1()
                .border_color(rgb(t.border))
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, cx| {
                            let at = Bounds::new(
                                bounds.origin + point(px(10.0), px(10.0)),
                                size(
                                    (bounds.size.width - px(20.0)).max(px(1.0)),
                                    (bounds.size.height - px(20.0)).max(px(1.0)),
                                ),
                            );
                            paint_grid(at, sync_mode == 2, channel_mode == 1, t, window, cx);
                            if sync_mode == 0 && channel_mode != 1 {
                                let y = (0.5 - (trigger * gain_lin).clamp(-1.0, 1.0) * 0.45)
                                    .clamp(0.0, 1.0);
                                window.paint_quad(fill(
                                    Bounds::new(
                                        at.origin + point(px(0.0), at.size.height * y),
                                        size(at.size.width, px(1.0)),
                                    ),
                                    alpha(t.gold, 0.55),
                                ));
                            }
                            window.with_content_mask(Some(ContentMask { bounds: at }), |window| {
                                let pick = |s: [f32; 2], ch: usize| -> f32 {
                                    match (channel_mode, ch) {
                                        (2, 0) => 0.5 * (s[0] + s[1]),
                                        (2, 1) => 0.5 * (s[0] - s[1]),
                                        (_, 0) => s[0],
                                        _ => s[1],
                                    }
                                };
                                for (ch, color) in [(0usize, t.accent), (1usize, t.secondary)] {
                                    let (center, amp) = if channel_mode == 1 {
                                        (if ch == 0 { 0.25 } else { 0.75 }, 0.21)
                                    } else {
                                        (0.5, 0.45)
                                    };
                                    paint_channel(
                                        at,
                                        &frames,
                                        |s| (pick(s, ch) * gain_lin).clamp(-1.0, 1.0),
                                        center,
                                        amp,
                                        color,
                                        window,
                                    );
                                }
                            });
                        },
                    )
                    .size_full(),
                ),
        )
}

fn paint_channel(
    at: Bounds<Pixels>,
    frames: &[[f32; 2]],
    sample: impl Fn([f32; 2]) -> f32,
    center_y: f32,
    amp_scale: f32,
    color: u32,
    window: &mut Window,
) {
    if frames.len() < 2 {
        return;
    }
    if frames.len() <= ENVELOPE_COLS * 2 {
        let denom = (frames.len() - 1) as f32;
        crate::plugin::plot::visuals::trace(
            at,
            frames
                .iter()
                .enumerate()
                .map(|(i, &s)| (i as f32 / denom, center_y - sample(s) * amp_scale)),
            rgb(color).into(),
            1.6,
            window,
        );
        return;
    }
    let mut mins = Vec::with_capacity(ENVELOPE_COLS);
    let mut maxs = Vec::with_capacity(ENVELOPE_COLS);
    for col in 0..ENVELOPE_COLS {
        let start = col * frames.len() / ENVELOPE_COLS;
        let end = ((col + 1) * frames.len() / ENVELOPE_COLS).max(start + 1);
        let mut lo = f32::INFINITY;
        let mut hi = f32::NEG_INFINITY;
        for &s in &frames[start..end.min(frames.len())] {
            let v = sample(s);
            lo = lo.min(v);
            hi = hi.max(v);
        }
        let x = col as f32 / (ENVELOPE_COLS - 1) as f32;
        mins.push((x, center_y - lo * amp_scale));
        maxs.push((x, center_y - hi * amp_scale));
    }
    let mut poly = PathBuilder::fill();
    poly.move_to(at.origin + point(at.size.width * maxs[0].0, at.size.height * maxs[0].1));
    for &(x, y) in &maxs[1..] {
        poly.line_to(at.origin + point(at.size.width * x, at.size.height * y));
    }
    for &(x, y) in mins.iter().rev() {
        poly.line_to(at.origin + point(at.size.width * x, at.size.height * y));
    }
    poly.close();
    if let Ok(path) = poly.build() {
        window.paint_path(path, alpha(color, 0.35));
    }
    crate::plugin::plot::visuals::trace(at, maxs.into_iter(), rgb(color).into(), 1.2, window);
    crate::plugin::plot::visuals::trace(at, mins.into_iter(), rgb(color).into(), 1.2, window);
}

fn paint_grid(
    at: Bounds<Pixels>,
    beat_grid: bool,
    split: bool,
    t: crate::ui::theme::Theme,
    window: &mut Window,
    _cx: &mut App,
) {
    let cols = if beat_grid { 4 } else { 8 };
    for i in 1..cols {
        let x = at.size.width * (i as f32 / cols as f32);
        window.paint_quad(fill(
            Bounds::new(at.origin + point(x, px(0.0)), size(px(1.0), at.size.height)),
            alpha(t.border, if i == cols / 2 { 0.7 } else { 0.35 }),
        ));
    }
    let centers: &[f32] = if split { &[0.25, 0.5, 0.75] } else { &[0.5] };
    for &c in centers {
        window.paint_quad(fill(
            Bounds::new(
                at.origin + point(px(0.0), at.size.height * c),
                size(at.size.width, px(1.0)),
            ),
            alpha(t.border, 0.7),
        ));
    }
}
