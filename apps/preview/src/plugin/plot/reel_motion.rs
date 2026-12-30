//! Only the hubs follow transport. Dial scales, pointers and the two reference
//! traces always describe the source values. No timer or new audio tap.
use crate::{
    app::preview::Preview,
    plugin::{
        appearance::Device,
        panel::window::{DetailTab, PluginWindow},
    },
};
use std::{
    cell::OnceCell,
    f64::consts::TAU,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

// Nominal illustrated pack size, independent of DSP delay.
const RADIUS_INCHES: f64 = 4.25;
const GAP: Duration = Duration::from_millis(250);

/// A short queue of *already heard* tape travel. The display consumes it between
/// transport reports. A late/paused engine can never make the reels free-run.
#[derive(Clone, Copy)]
struct Travel {
    at: Instant,
    remaining: f64,
    radians_per_second: f64,
}

impl Travel {
    fn left(self, now: Instant) -> f64 {
        (self.remaining
            - now.saturating_duration_since(self.at).as_secs_f64() * self.radians_per_second)
            .max(0.)
    }
}

#[derive(Default)]
pub(crate) struct Reels {
    progress: Option<(u64, u64, Instant)>,
    phase: f64,
    travel: Option<Travel>,
    pub(super) surface: OnceCell<gpui::Entity<super::tape::Surface>>,
}

impl Reels {
    pub(super) fn pose(&self, now: Instant) -> (f32, bool) {
        let left = self.travel.map_or(0., |x| x.left(now));
        ((self.phase + left).rem_euclid(TAU) as f32, left > 0.)
    }

    fn step(&mut self, now: Instant, epoch: u64, frame: u64, sample_rate: u32, ips: f64) -> bool {
        let Some((last_epoch, last_frame, at)) = self.progress else {
            self.progress = Some((epoch, frame, now));
            return false;
        };
        if last_epoch == epoch && frame == last_frame {
            return false;
        }
        self.progress = Some((epoch, frame, now));
        let advanced = frame.saturating_sub(last_frame);
        if epoch != last_epoch
            || advanced == 0
            || advanced > u64::from(sample_rate) / 4
            || now.saturating_duration_since(at) > GAP
        {
            return self.freeze(now);
        }
        let velocity = ips / RADIUS_INCHES;
        let delta = advanced as f64 / f64::from(sample_rate) * velocity;
        let remaining = self.travel.map_or(0., |x| x.left(now)) + delta;
        self.phase = (self.phase - delta).rem_euclid(TAU);
        // Absorb small differences between the display and the engine report cadence.
        // Only a delayed UI catches up faster. Never turn past the measured phase.
        let correction = (remaining / velocity - 0.050) * 4.;
        self.travel = Some(Travel {
            at: now,
            remaining,
            radians_per_second: velocity * (1. + correction.clamp(-0.12, 0.5)),
        });
        true
    }

    fn freeze(&mut self, now: Instant) -> bool {
        let Some(travel) = self.travel.take() else {
            return false;
        };
        self.phase = (self.phase + travel.left(now)).rem_euclid(TAU);
        true
    }

    fn hold(&mut self, now: Instant) -> bool {
        self.progress = None;
        self.freeze(now)
    }
}

impl PluginWindow {
    pub(crate) fn observe_reels(&mut self, owner: &Preview, cx: &gpui::App) -> bool {
        let now = Instant::now();
        if self.device != Device::Tape
            || !owner.playback.playing
            || self.tab != DetailTab::Panel
            || !super::navigation::Layout::new(
                self.width,
                self.plots.len(),
                true,
                self.compact_plot,
            )
            .visible(0)
            || crate::ui::motion::reduced(cx)
        {
            return self.reels.hold(now);
        }
        let Some(details) = &self.details else {
            return self.reels.hold(now);
        };
        if details
            .parameters
            .iter()
            .any(|p| p.host && p.spec.id == "bypass" && p.value >= 0.5)
        {
            return self.reels.hold(now);
        }
        let Some(speed) = details
            .parameters
            .iter()
            .find(|p| !p.host && p.spec.id == "speed")
        else {
            return self.reels.hold(now);
        };
        self.reels.step(
            now,
            self.project.telemetry.epoch.load(Ordering::Relaxed),
            owner.playback.audible,
            self.project.snapshot.sample_rate,
            if speed.value < 0.5 { 15. } else { 30. },
        )
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/plot/reel_motion.rs"]
mod tests;
