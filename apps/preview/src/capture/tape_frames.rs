//! Opt-in GPUI timing. Distinguish paint cadence from the animation's progress.
mod poll;
use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

const WARMUP: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Display,
    Uncapped,
    Passive,
    Forced,
}

impl Mode {
    fn read() -> Option<Self> {
        let value = std::env::var("OXITONE_PREVIEW_CAPTURE_TAPE_FRAMES").ok()?;
        if std::env::var_os("OXITONE_PREVIEW_CAPTURE").is_none()
            || std::env::var("OXITONE_PREVIEW_SIMULATED").as_deref() != Ok("1")
        {
            return None;
        }
        match value.as_str() {
            "1" => Some(Self::Display),
            "uncapped" => Some(Self::Uncapped),
            "passive" => Some(Self::Passive),
            "forced" => Some(Self::Forced),
            _ => panic!("expected 1, uncapped, passive or forced for Tape timing"),
        }
    }

    fn uncapped(self) -> bool {
        matches!(self, Self::Uncapped | Self::Passive)
    }
}

pub(super) fn passive() -> bool {
    Mode::read() == Some(Mode::Passive)
}

pub(super) fn foreground() -> bool {
    matches!(Mode::read(), Some(Mode::Display | Mode::Uncapped))
}

pub(super) fn uncapped() -> bool {
    Mode::read().is_some_and(Mode::uncapped)
}

struct Frames {
    mode: Mode,
    start: Instant,
    first: Option<Instant>,
    last_draw: Option<Instant>,
    last_pose: Option<(Instant, f32)>,
    pose_intervals: Vec<f64>,
    gaps: Vec<[f64; 2]>,
    polls: poll::Polls,
    draw_intervals: Vec<f64>,
    paint: Vec<f64>,
    active: usize,
    repeated: usize,
}

fn millis(end: Instant, start: Instant) -> f64 {
    end.saturating_duration_since(start).as_secs_f64() * 1_000.
}

impl Frames {
    fn new(now: Instant, mode: Mode) -> Self {
        Self {
            mode,
            start: now + WARMUP,
            first: None,
            last_draw: None,
            last_pose: None,
            pose_intervals: Vec::new(),
            gaps: Vec::new(),
            polls: poll::Polls::default(),
            draw_intervals: Vec::new(),
            paint: Vec::new(),
            active: 0,
            repeated: 0,
        }
    }

    fn record(&mut self, now: Instant, phase: f32, active: bool, elapsed: f64) {
        if now < self.start {
            return;
        }
        self.first.get_or_insert(now);
        self.paint.push(elapsed);
        self.active += usize::from(active);
        if let Some(at) = self.last_draw.replace(now) {
            self.draw_intervals.push(millis(now, at));
        }
        if let Some((at, previous)) = self.last_pose {
            if phase == previous {
                self.repeated += 1;
                return;
            }
            let interval = millis(now, at);
            if interval > 50. {
                self.gaps.push([millis(now, self.start), interval]);
            }
            self.pose_intervals.push(interval);
        }
        self.last_pose = Some((now, phase));
    }

    fn report(self, now: Instant) -> serde_json::Value {
        let elapsed = self.pose_intervals.iter().sum::<f64>();
        let rate = (elapsed > 0.).then(|| 1000. * self.pose_intervals.len() as f64 / elapsed);
        serde_json::json!({
            "distinctPosesPerSecond": rate,
            "activeWindowPaints": self.active,
            "inactiveLimitRemovedForProbe": self.mode.uncapped(),
            "passive": self.mode == Mode::Passive,
            "poseIntervalsOver50Ms": self.gaps.len(),
            "poseGaps": self.gaps,
            "uiPoll": self.polls.report(),
            "forcedRedraw": self.mode == Mode::Forced,
            "observedMs": millis(now, self.start),
            "untilFirstPaintMs": millis(self.first.unwrap_or(now), self.start),
            "sinceLastPoseMs": millis(now, self.last_pose.map_or(self.start, |(at, _)| at)),
            "repeatedPaints": self.repeated,
            "paintIntervalMs": summary(self.draw_intervals),
            "poseIntervalMs": summary(self.pose_intervals),
            "deckPaintUs": summary(self.paint),
        })
    }
}

thread_local! {
    static FRAMES: RefCell<Option<Frames>> = const { RefCell::new(None) };
}

pub(super) fn begin() {
    if let Some(mode) = Mode::read() {
        FRAMES.with(|data| *data.borrow_mut() = Some(Frames::new(Instant::now(), mode)));
    }
}

/// Manual displayLayer calls restart the display link. Keep them out of
/// the observation window even on a desktop that would otherwise need them.
#[cfg(target_os = "macos")]
pub(super) fn present(due: Instant, wake: Instant, draw: impl FnOnce() -> (Instant, Instant)) {
    let driving = FRAMES.with(|data| {
        data.borrow()
            .as_ref()
            .is_none_or(|f| f.mode == Mode::Forced)
    });
    // Drawing may itself record a Tape pose. Hold no probe borrow across it.
    let layer = driving.then(draw);
    let done = Instant::now();
    FRAMES.with(|data| {
        if let Some(f) = data.borrow_mut().as_mut() {
            f.polls.record(f.start, due, wake, layer, done);
        }
    });
}

pub(crate) fn paint(phase: f32, active: bool, draw: impl FnOnce()) {
    if !FRAMES.with(|data| data.borrow().is_some()) {
        draw();
        return;
    }
    let now = Instant::now();
    draw();
    let elapsed = now.elapsed().as_secs_f64() * 1_000_000.;
    FRAMES.with(|data| {
        if let Some(frames) = data.borrow_mut().as_mut() {
            frames.record(now, phase, active, elapsed);
        }
    });
}

pub(super) fn summary(mut samples: Vec<f64>) -> serde_json::Value {
    samples.sort_by(f64::total_cmp);
    let percentile = |p: usize| samples.get((samples.len() * p).div_ceil(100).saturating_sub(1));
    serde_json::json!({
        "count": samples.len(), "p50": percentile(50), "p95": percentile(95),
        "p99": percentile(99), "max": samples.last(),
    })
}

pub(super) fn finish(cx: &gpui::App) {
    let Some(frames) = FRAMES.with(|data| data.take()) else {
        return;
    };
    let mut report = frames.report(Instant::now());
    report["power"] = format!("{:?}", cx.power_mode()).into();
    report["thermal"] = format!("{:?}", cx.thermal_state()).into();
    eprintln!("Tape frame timing {report}");
}

#[cfg(test)]
#[path = "../../tests/unit/capture/tape_frames.rs"]
mod tests;
