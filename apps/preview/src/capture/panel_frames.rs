//! Opt-in GPUI measurements at the beginning of workspace composition and its final
//! paint marker. The display link, presenter and audio engine keep their usual clocks.
use super::tape_frames::summary;
use gpui::{canvas, IntoElement, Styled};
use std::{cell::RefCell, time::Instant};

/// The stress driver is only available to isolated, simulated captures. Normal
/// windows keep GPUI's full power, thermal and inactivity policy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Cadence {
    Display,
    Passive,
    Forced,
    Stress,
}

impl Cadence {
    pub(super) fn read() -> Option<Self> {
        let mode = std::env::var("OXITONE_PREVIEW_CAPTURE_PANEL_TIMING").ok()?;
        if std::env::var_os("OXITONE_PREVIEW_CAPTURE").is_none()
            || std::env::var("OXITONE_PREVIEW_SIMULATED").as_deref() != Ok("1")
            || std::env::var("OXITONE_PREVIEW_CAPTURE_LAYOUT").as_deref() != Ok("performance")
        {
            return None;
        }
        match mode.as_str() {
            "1" => Some(Self::Display),
            "passive" => Some(Self::Passive),
            "forced" => Some(Self::Forced),
            "stress" => Some(Self::Stress),
            _ => None,
        }
    }

    pub(super) fn uncapped(self) -> bool {
        matches!(self, Self::Stress | Self::Passive)
    }

    #[cfg(target_os = "macos")]
    pub(super) fn requested_hz(self) -> Option<u32> {
        match self {
            Self::Display | Self::Passive => None,
            Self::Forced => Some(60),
            Self::Stress => Some(120),
        }
    }
}

thread_local! {
    static PROBE: RefCell<Option<Probe>> = const { RefCell::new(None) };
}

struct Probe {
    start: Instant,
    first: Option<Instant>,
    last: Option<Instant>,
    pending: Option<(u64, Instant)>,
    last_input: Option<Instant>,
    input_intervals: Vec<f64>,
    dispatch: Vec<f64>,
    slow: Vec<Gap>,
    pose: Option<(Instant, f32)>,
    motion: Vec<f64>,
    active: usize,
    panel_renders: usize,
    paint: Vec<f64>,
    intervals: Vec<f64>,
    responses: Vec<f64>,
}

struct Gap {
    at_ms: f64,
    between_ms: f64,
    render_ms: f64,
    queued_ms: Option<f64>,
    active: bool,
}

pub(crate) struct Frame {
    at: Instant,
    stamp: u64,
}

fn ms(at: Instant, start: Instant) -> f64 {
    at.saturating_duration_since(start).as_secs_f64() * 1000.
}

impl Probe {
    fn new(start: Instant) -> Self {
        Self {
            start,
            first: None,
            last: None,
            pending: None,
            last_input: None,
            input_intervals: Vec::with_capacity(80),
            dispatch: Vec::with_capacity(80),
            slow: Vec::with_capacity(4),
            pose: None,
            motion: Vec::with_capacity(240),
            active: 0,
            panel_renders: 0,
            paint: Vec::with_capacity(240),
            intervals: Vec::with_capacity(240),
            responses: Vec::with_capacity(100),
        }
    }

    fn painted(&mut self, frame: Frame, now: Instant, active: bool) {
        if frame.at < self.start {
            return;
        }
        self.active += usize::from(active);
        self.first.get_or_insert(now);
        self.paint.push(ms(now, frame.at));
        let previous = self.last.replace(now);
        let gap = ms(now, previous.unwrap_or(self.start));
        if previous.is_some() {
            self.intervals.push(gap);
        }
        if gap > 50. {
            self.slow.push(Gap {
                at_ms: ms(now, self.start),
                between_ms: gap,
                render_ms: ms(now, frame.at),
                queued_ms: self.pending.map(|(_, t)| ms(now, t)),
                active,
            });
        }
        if let Some((stamp, queued)) = self.pending {
            if frame.stamp != stamp && frame.at >= queued {
                self.responses.push(ms(now, queued));
                self.pending = None;
            }
        }
    }

    fn report(self, now: Instant) -> serde_json::Value {
        serde_json::json!({
            "observedMs": ms(now, self.start),
            "activePaints": self.active,
            "panelRenders": self.panel_renders,
            "firstMs": self.first.map(|first| ms(first, self.start)),
            "poseIntervalMs": summary(self.motion),
            "inputIntervalMs": summary(self.input_intervals),
            "dispatchMs": summary(self.dispatch),
            "gapsOver50Ms": self.slow.into_iter().map(|gap| serde_json::json!({
                "atMs": gap.at_ms, "gapMs": gap.between_ms, "renderMs": gap.render_ms,
                "queuedMs": gap.queued_ms, "active": gap.active,
            })).collect::<Vec<_>>(),
            "tailMs": ms(now, self.last.unwrap_or(self.start)),
            "renderMs": summary(self.paint),
            "intervalMs": summary(self.intervals),
            "inputToPaintMs": summary(self.responses),
        })
    }
}

/// Distinct tape or modulation-marker positions. Repainting an unchanged
/// position between telemetry ticks must not count as an animation update.
pub(crate) fn animated(position: f32) {
    PROBE.with(|slot| {
        let mut slot = slot.borrow_mut();
        let Some(probe) = slot.as_mut() else { return };
        if let Some((previous, value)) = probe.pose {
            if value == position {
                return;
            }
            let now = Instant::now();
            probe.motion.push(ms(now, previous));
            probe.pose = Some((now, position));
        } else {
            probe.pose = Some((Instant::now(), position));
        }
    });
}

pub(crate) fn rendered_panel() {
    PROBE.with(|slot| {
        if let Some(probe) = slot.borrow_mut().as_mut() {
            probe.panel_renders += 1;
        }
    });
}

pub(crate) fn begin_render(stamp: u64) -> Option<Frame> {
    PROBE.with(|slot| {
        slot.borrow().as_ref().map(|_| Frame {
            at: Instant::now(),
            stamp,
        })
    })
}

impl Frame {
    pub(crate) fn marker(self) -> impl IntoElement {
        canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                PROBE.with(|slot| {
                    if let Some(probe) = slot.borrow_mut().as_mut() {
                        probe.painted(self, Instant::now(), window.is_window_active());
                    }
                });
            },
        )
        .absolute()
        .inset_0()
        .size_full()
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn begin() -> Instant {
    let start = Instant::now();
    PROBE.with(|slot| slot.replace(Some(Probe::new(start))));
    start
}

/// If movements coalesce, time the oldest still-unpainted movement.
#[cfg(target_os = "macos")]
pub(crate) fn movement(stamp: u64, dispatch: impl FnOnce()) {
    let start = Instant::now();
    PROBE.with(|slot| {
        let mut slot = slot.borrow_mut();
        let probe = slot.as_mut().unwrap();
        if let Some(last) = probe.last_input.replace(start) {
            probe.input_intervals.push(ms(start, last));
        }
        probe.pending.get_or_insert((stamp, start));
    });
    dispatch();
    let end = Instant::now();
    PROBE.with(|slot| {
        slot.borrow_mut()
            .as_mut()
            .unwrap()
            .dispatch
            .push(ms(end, start))
    });
}

#[cfg(target_os = "macos")]
pub(crate) fn finish() -> serde_json::Value {
    PROBE.with(|slot| slot.take().unwrap().report(Instant::now()))
}

#[cfg(test)]
#[path = "../../tests/unit/capture/panel_frames.rs"]
mod tests;
