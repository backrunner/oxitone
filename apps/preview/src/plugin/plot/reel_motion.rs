//! Only the hubs follow transport. Dial scales, pointers and the two reference
//! traces always describe the source values. No timer or new audio tap.
use crate::{
    app::preview::Preview,
    plugin::{
        appearance::Device,
        panel::window::{DetailTab, PluginWindow},
    },
};
use std::{f64::consts::TAU, sync::atomic::Ordering};

// Fixed radius of the drawn winding. Both reels carry the same apparent pack.
// This illustrates nominal tape travel, not a measurement of DSP delay.
const RADIUS_INCHES: f64 = 4.25;

#[derive(Default)]
pub(crate) struct Reels {
    progress: Option<(u64, u64)>,
    phase: f64,
}

impl Reels {
    pub(crate) fn angle(&self) -> f32 {
        self.phase as f32
    }

    fn step(&mut self, epoch: u64, frame: u64, sample_rate: u32, ips: f64) -> bool {
        let Some((last_epoch, last_frame)) = self.progress.replace((epoch, frame)) else {
            return false;
        };
        // Preserve the pose across seeks, loop wraps and long UI stalls.
        let advanced = frame.saturating_sub(last_frame);
        if epoch != last_epoch || advanced == 0 || advanced > u64::from(sample_rate) / 4 {
            return false;
        }
        let travel = advanced as f64 / f64::from(sample_rate) * ips;
        // The tape crosses the heads from left to right, below both reels.
        self.phase = (self.phase - travel / RADIUS_INCHES).rem_euclid(TAU);
        true
    }

    fn hold(&mut self) -> bool {
        self.progress = None;
        false
    }
}

impl PluginWindow {
    pub(crate) fn observe_reels(&mut self, owner: &Preview, cx: &gpui::App) -> bool {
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
            return self.reels.hold();
        }
        let Some(details) = &self.details else {
            return self.reels.hold();
        };
        if details
            .parameters
            .iter()
            .any(|p| p.host && p.spec.id == "bypass" && p.value >= 0.5)
        {
            return self.reels.hold();
        }
        let Some(speed) = details
            .parameters
            .iter()
            .find(|p| !p.host && p.spec.id == "speed")
        else {
            return self.reels.hold();
        };
        self.reels.step(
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
