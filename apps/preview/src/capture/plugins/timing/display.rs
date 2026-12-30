//! Schedule optional probes without changing the ordinary display path.
//! Segment time spent inside the synchronous layer request from time
//! waiting for the next request to actually reach the UI thread.
use crate::capture::{panel_frames, surface::Surface, tape_frames::summary};
use gpui::AsyncApp;
use std::time::{Duration, Instant};

struct Requests {
    start: Instant,
    samples: Vec<Request>,
}

struct Request {
    at: f64,
    wake: f64,
    layer: f64,
    display: f64,
    flush: f64,
}

fn ms(end: Instant, from: Instant) -> f64 {
    end.saturating_duration_since(from).as_secs_f64() * 1000.
}

impl Requests {
    fn record(&mut self, due: Instant, now: Instant, display: Instant, done: Instant) {
        self.samples.push(Request {
            at: ms(now, self.start),
            wake: ms(now, due),
            layer: ms(done, now),
            display: ms(display, now),
            flush: ms(done, display),
        });
    }

    fn append(self, data: &mut serde_json::Value) {
        let samples = &self.samples;
        data["requestWakeDelayMs"] = summary(samples.iter().map(|s| s.wake).collect());
        data["layerCallMs"] = summary(samples.iter().map(|s| s.layer).collect());
        data["displayLayerMs"] = summary(samples.iter().map(|s| s.display).collect());
        data["captureFlushMs"] = summary(samples.iter().map(|s| s.flush).collect());
        // Use the same time origin as gapsOver50Ms. Serialize only after
        // the timed phase so a long request does not slow down the next one.
        data["slowRequests"] = serde_json::json!(samples.iter().filter(|s| s.wake > 16. || s.layer > 16.).map(|s| serde_json::json!({
            "startMs": s.at, "wakeDelayMs": s.wake, "displayLayerMs": s.display, "captureFlushMs": s.flush,
        })).collect::<Vec<_>>());
    }
}

pub(super) struct Display<'a> {
    surface: &'a Surface,
    interval: Option<Duration>,
    next: Instant,
    returned: Instant,
    requests: Option<Requests>,
}

impl<'a> Display<'a> {
    pub(super) fn new(surface: &'a Surface, hz: Option<u32>) -> Self {
        let now = Instant::now();
        Self {
            surface,
            interval: hz.map(|hz| Duration::from_secs_f64(1. / f64::from(hz))),
            next: now,
            returned: now,
            requests: None,
        }
    }

    pub(super) fn begin(&mut self) {
        let start = panel_frames::begin();
        self.requests = self.interval.map(|_| Requests {
            start,
            samples: Vec::with_capacity(240),
        });
        self.returned = start;
    }

    pub(super) fn finish(&mut self) -> serde_json::Value {
        let mut data = panel_frames::finish();
        if let Some(samples) = self.requests.take() {
            samples.append(&mut data);
        }
        data
    }

    pub(super) async fn wait(&mut self, cx: &AsyncApp, ms: u64) {
        let end = Instant::now() + Duration::from_millis(ms);
        loop {
            let now = Instant::now();
            if now >= end {
                return;
            }
            let until = if let Some(interval) = self.interval {
                if now >= self.next {
                    // window.refresh() also discards otherwise reusable views.
                    let displayed = self.surface.redraw();
                    let done = Instant::now();
                    if let Some(requests) = &mut self.requests {
                        requests.record(self.next.max(self.returned), now, displayed, done);
                    }
                    self.returned = done;
                    self.next = now + interval;
                    continue;
                }
                end.min(self.next)
            } else {
                end
            };
            cx.background_executor()
                .timer(until.saturating_duration_since(now))
                .await;
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/capture/display_requests.rs"]
mod tests;
