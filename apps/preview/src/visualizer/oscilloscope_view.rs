//! Scope readout and waveform. The ruler follows the samples available in the ring.
use super::{
    oscilloscope::{channels, OscilloscopeState},
    oscilloscope_plot::Scope,
    plot_area::{key, readings, PlotArea},
    Params,
};
use crate::plugin::{controls::parameter_drag::Range, panel::window::PluginWindow};
use gpui::{prelude::*, *};

pub fn view(
    state: Option<&OscilloscopeState>,
    p: &Params<'_>,
    sample_rate: f64,
    bpm: f64,
    this: &PluginWindow,
    cx: &Context<PluginWindow>,
) -> Div {
    let t = this.screen_theme();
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

    let scope = Scope {
        mode: channel_mode,
        gain: gain_lin,
        span_ms: if frames.is_empty() {
            span_seconds * 1000.
        } else {
            frames.len() as f64 * 1000. / sample_rate
        },
        beat_ms: (sync_mode == 2).then_some(60_000. / bpm.max(20.)),
        hover: this.visualizer_hover,
    };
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
    let (left, right) = if channel_mode == 2 {
        ("M", "S")
    } else {
        ("L", "R")
    };
    let trigger_on = sync_mode == 0;
    let plot = PlotArea {
        left: 44.,
        top: 13.,
        right: if trigger_on { 68. } else { 14. },
        bottom: 28.,
    };
    let probe = scope.hover.and_then(|(x, _)| {
        let idx = (x * frames.len().saturating_sub(1) as f32).round() as usize;
        let [a, b] = channels(*frames.get(idx)?, channel_mode);
        Some(format!(
            "{:.2} ms   {left} {a:+.3}   {right} {b:+.3}",
            idx as f64 * 1000. / sample_rate
        ))
    });
    let readout = probe.unwrap_or_else(|| {
        format!(
            "Peak {}   RMS {}   DC {dc:+.4}",
            fmt_db(peak_db),
            fmt_db(rms_db)
        )
    });
    let legend = div()
        .flex()
        .items_center()
        .gap_3()
        .child(key(left, t.accent))
        .child(key(right, t.secondary))
        .when(this.width > 540., |d| {
            d.child(format!("{:.2} ms", scope.span_ms))
        });
    div()
        .w_full()
        .flex_grow(1.)
        .flex()
        .flex_col()
        .child(readings(t).child(readout).child(legend))
        .child(
            plot.interactive(
                "visualizer-oscilloscope-canvas",
                this.plot_height(260., 196.),
                this,
                cx,
                move |at, w, cx| scope.draw(&frames, at, t, w, cx),
            )
            .when(trigger_on, |d| {
                let limit = 1. / f64::from(gain_lin);
                let channel = if channel_mode == 1 { "L" } else { "M" };
                d.child(plot.reference(
                    this,
                    cx,
                    crate::plugin::plot::graph::handle::Axis::new(
                        "triggerLevel",
                        Range::linear(-limit, limit),
                    ),
                    f64::from(trigger),
                    format!("{channel} {trigger:+.2}"),
                    scope.height(),
                ))
            }),
        )
}
