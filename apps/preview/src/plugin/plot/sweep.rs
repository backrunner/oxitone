//! Tracking dots on modulation cycles. The phase is nominal: it follows the transport at the
//! source rate, starting at zero, and does not read the oscillator inside the effect.
use crate::{
    app::preview::{alpha, Preview},
    plugin::{
        panel::window::{DetailTab, PluginWindow},
        plot::dispatch::Plot,
        skin::glow,
    },
    ui::theme::Theme,
};
use gpui::*;
use std::{sync::atomic::Ordering, time::Instant};

/// Only interpolate travel that transport has already reported. Keeping whole turns
/// prevents a loop at phase one from running backwards across the diagram.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sweep {
    epoch: u64,
    frame: u64,
    clock: (Option<f64>, Option<(f64, bool)>),
    at: Instant,
    from: f64,
    to: f64,
    seconds: f64,
}

impl Sweep {
    fn between(self, previous: Option<Self>, sample_rate: u32) -> Self {
        let Some(old) = previous.filter(|old| old.epoch == self.epoch && old.clock == self.clock)
        else {
            return self;
        };
        if old.frame == self.frame {
            return old;
        }
        let dt = self.frame.saturating_sub(old.frame) as f64 / f64::from(sample_rate);
        if dt == 0.
            || dt > 0.25
            || self.to <= old.to
            || self.at.saturating_duration_since(old.at).as_secs_f64() > 0.25
        {
            return self;
        }
        let from = old.position(self.at).0;
        Self {
            from,
            seconds: dt.clamp(0.008, 0.05),
            ..self
        }
    }

    fn position(self, at: Instant) -> (f64, bool) {
        let elapsed = at.saturating_duration_since(self.at).as_secs_f64();
        if elapsed >= self.seconds {
            return (self.to, false);
        }
        (
            self.from + (self.to - self.from) * elapsed / self.seconds,
            true,
        )
    }
}

/// Cycles completed after `seconds` or `beats` of playback.
fn cycles(rate_hz: Option<f64>, period: Option<(f64, bool)>, seconds: f64, beats: f64) -> f64 {
    match (rate_hz, period) {
        (Some(rate), _) => seconds * rate,
        (_, Some((period, true))) if period > 0. => seconds / period,
        (_, Some((period, false))) if period > 0. => beats / period,
        _ => 0.,
    }
}

impl PluginWindow {
    pub(crate) fn observe_sweep(&mut self, owner: &Preview, cx: &App) -> bool {
        let next = self.sweep_phase(owner, cx);
        std::mem::replace(&mut self.sweep, next) != next
    }

    fn sweep_phase(&self, owner: &Preview, cx: &App) -> Option<Sweep> {
        if self.device != crate::plugin::appearance::Device::Motion
            || !owner.playback.playing
            || self.tab != DetailTab::Panel
        {
            return None;
        }
        let details = self.details.as_ref()?;
        let host = |id: &str| {
            details
                .parameters
                .iter()
                .find(|p| p.host && p.spec.id == id)
        };
        if host("bypass").is_some_and(|p| p.value >= 0.5) {
            return None;
        }
        let value = |id: &str| {
            details
                .parameters
                .iter()
                .find(|p| !p.host && p.spec.id == id)
                .map(|p| p.value)
        };
        let (rate, period) = match details.info.descriptor.plugin_id.as_str() {
            "oxitone.chorus" | "oxitone.flanger" | "oxitone.phaser" => {
                (Some(value("rateHz")?), None)
            }
            "oxitone.auto-pan" => {
                let timed = super::effects::time::active_parameter(details, "rateSeconds");
                let id = if timed { "rateSeconds" } else { "rateBeats" };
                (None, Some((value(id)?, timed)))
            }
            _ => return None,
        };
        if crate::ui::motion::reduced(cx) {
            return None;
        }
        let frame = owner.playback.audible;
        let sample_rate = self.project.snapshot.sample_rate;
        let seconds = frame as f64 / f64::from(sample_rate);
        let beat = if matches!(period, Some((_, false))) {
            self.project.beat(frame)
        } else {
            0.
        };
        let turns = cycles(rate, period, seconds, beat);
        Some(
            Sweep {
                epoch: self.project.telemetry.epoch.load(Ordering::Relaxed),
                frame,
                clock: (rate, period),
                at: Instant::now(),
                from: turns,
                to: turns,
                seconds: 0.,
            }
            .between(self.sweep, sample_rate),
        )
    }
}

/// Value of a trace drawn left to right, interpolated between its points.
fn sample(points: &[(f32, f32)], x: f32) -> Option<f32> {
    let next = points.partition_point(|p| p.0 < x).max(1);
    let (a, b) = (points.get(next - 1)?, points.get(next)?);
    let span = (b.0 - a.0).max(1e-6);
    Some(a.1 + (b.1 - a.1) * (x - a.0) / span)
}

/// `at` is the chart area inside the axes.
pub(super) fn paint(plot: &Plot, sweep: Sweep, at: Bounds<Pixels>, t: Theme, w: &mut Window) {
    let (turns, moving) = sweep.position(Instant::now());
    let phase = turns.rem_euclid(1.) as f32;
    crate::capture::panel_frames::animated(phase);
    if moving && w.content_mask().bounds.intersects(&at) {
        w.request_animation_frame();
    }
    let x = at.left() + at.size.width * phase;
    w.paint_quad(fill(
        Bounds::new(point(x, at.top()), size(px(1.), at.size.height)),
        linear_gradient(
            180.,
            linear_color_stop(alpha(t.accent, 0.), 0.),
            linear_color_stop(alpha(t.accent, 0.5), 1.),
        ),
    ));
    for trace in plot.traces.iter().rev() {
        if let Some(y) = sample(&trace.points, phase) {
            let center = point(x, at.top() + at.size.height * y);
            glow::dot(center, 4., t.track(trace.color), w);
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/plot/sweep.rs"]
mod tests;
