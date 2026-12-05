//! GPUI readout cards and history graph for ITU-R BS.1770-4 loudness metering.
use super::loudness::{LoudnessState, MAX_HISTORY};
use super::Params;
use crate::app::preview::alpha;
use crate::plugin::panel::window::PluginWindow;
use crate::ui::tokens::font;
use gpui::{prelude::*, *};

pub fn view(state: Option<&LoudnessState>, p: &Params<'_>, this: &PluginWindow) -> Div {
    let t = this.theme;
    let target = p.v("targetLufs", -14.0) as f32;
    let history_secs = p.v("historySeconds", 15.0);
    let range_db = p.v("rangeDb", 48.0) as f32;
    let (m, s, i, tp, crest) = state.map_or(
        (
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
            0.0,
        ),
        LoudnessState::metrics,
    );
    let max_pts = (history_secs * 10.0)
        .round()
        .clamp(10.0, MAX_HISTORY as f64) as usize;
    let history = state.map(|st| st.tail_history(max_pts)).unwrap_or_default();

    let fmt_lufs = |v: f32| {
        if v.is_finite() {
            format!("{v:.1} LUFS")
        } else {
            "−∞ LUFS".into()
        }
    };
    let fmt_tp = if tp.is_finite() {
        format!("{tp:+.1} dBTP")
    } else {
        "−∞ dBTP".into()
    };

    let min_lufs = -range_db;
    let norm = |v: f32| {
        if v.is_finite() {
            ((v - min_lufs) / range_db.max(12.0)).clamp(0.0, 1.0)
        } else {
            0.0
        }
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .gap_2()
                .child(card("Momentary", fmt_lufs(m), norm(m), t.accent, t))
                .child(card("Short-term", fmt_lufs(s), norm(s), t.secondary, t))
                .child(card("Integrated", fmt_lufs(i), norm(i), t.gold, t))
                .child(card(
                    "True Peak / Crest",
                    format!("{fmt_tp} · {crest:.1} dB"),
                    ((tp + 36.0) / 36.0).clamp(0.0, 1.0),
                    if tp > 0.0 { t.danger } else { t.accent },
                    t,
                )),
        )
        .child(
            div()
                .w_full()
                .h(px(195.0))
                .rounded_md()
                .bg(rgb(t.scope))
                .border_1()
                .border_color(rgb(t.border))
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, cx| {
                            let at = Bounds::new(
                                bounds.origin + point(px(38.0), px(10.0)),
                                size(
                                    (bounds.size.width - px(50.0)).max(px(1.0)),
                                    (bounds.size.height - px(22.0)).max(px(1.0)),
                                ),
                            );
                            paint_history(
                                at, &history, max_pts, min_lufs, range_db, target, t, window, cx,
                            );
                        },
                    )
                    .size_full(),
                ),
        )
}

fn card(label: &str, value: String, frac: f32, color: u32, t: crate::ui::theme::Theme) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .p_2()
        .rounded_md()
        .bg(rgb(t.scope))
        .border_1()
        .border_color(rgb(t.border))
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(px(font::CAPTION))
                .text_color(rgb(t.muted))
                .truncate()
                .child(label.to_owned()),
        )
        .child(
            div()
                .text_size(px(font::SMALL))
                .font(crate::ui::theme::numeric_font(FontWeight::SEMIBOLD))
                .text_color(rgb(if color == t.danger { t.danger } else { t.text }))
                .truncate()
                .child(value),
        )
        .child(
            div()
                .w_full()
                .h(px(4.0))
                .rounded_full()
                .bg(rgb(t.border))
                .child(
                    div()
                        .h_full()
                        .w(relative(frac))
                        .rounded_full()
                        .bg(rgb(color)),
                ),
        )
}

#[allow(clippy::too_many_arguments)]
fn paint_history(
    at: Bounds<Pixels>,
    history: &[(f32, f32)],
    max_pts: usize,
    min_lufs: f32,
    range_db: f32,
    target: f32,
    t: crate::ui::theme::Theme,
    window: &mut Window,
    cx: &mut App,
) {
    let span = range_db.max(12.0);
    let y_of = |lufs: f32| (1.0 - ((lufs - min_lufs) / span).clamp(0.0, 1.0)).clamp(0.0, 1.0);
    for frac in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
        let lufs = min_lufs + span * (1.0 - frac);
        let pos = at.origin + point(px(0.0), at.size.height * frac);
        window.paint_quad(fill(
            Bounds::new(pos, size(at.size.width, px(1.0))),
            alpha(t.border, 0.4),
        ));
        crate::plugin::plot::graph::paint::text(
            &format!("{lufs:.0}"),
            pos - point(px(32.0), px(6.0)),
            t.muted,
            None,
            window,
            cx,
        );
    }
    let ty = y_of(target);
    window.paint_quad(fill(
        Bounds::new(
            at.origin + point(px(0.0), at.size.height * ty),
            size(at.size.width, px(1.0)),
        ),
        alpha(t.gold, 0.75),
    ));
    if history.len() < 2 {
        return;
    }
    let denom = (max_pts.max(2) - 1) as f32;
    let start_idx = max_pts.saturating_sub(history.len());
    let trace_of = |pick: fn(&(f32, f32)) -> f32| -> Vec<(f32, f32)> {
        history
            .iter()
            .enumerate()
            .filter_map(|(idx, pt)| {
                let v = pick(pt);
                v.is_finite()
                    .then(|| ((start_idx + idx) as f32 / denom, y_of(v)))
            })
            .collect()
    };
    window.with_content_mask(Some(ContentMask { bounds: at }), |window| {
        let mom = trace_of(|pt| pt.0);
        if mom.len() >= 2 {
            crate::plugin::plot::visuals::trace(
                at,
                mom.into_iter(),
                alpha(t.accent, 0.7).into(),
                1.3,
                window,
            );
        }
        let short = trace_of(|pt| pt.1);
        if short.len() >= 2 {
            crate::plugin::plot::visuals::trace(
                at,
                short.into_iter(),
                rgb(t.secondary).into(),
                2.0,
                window,
            );
        }
    });
}
