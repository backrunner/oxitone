//! Keep the capture timer and synchronous display requests on the pose clock.
//! Passive probes only observe the timer and never touch the native layer.
use super::{millis, summary};
use std::time::Instant;

#[derive(Default)]
pub(super) struct Polls {
    samples: Vec<Sample>,
}

struct Sample {
    at: f64,
    wake: f64,
    prepare: f64,
    display: Option<f64>,
    flush: Option<f64>,
}

impl Polls {
    pub(super) fn record(
        &mut self,
        start: Instant,
        due: Instant,
        wake: Instant,
        layer: Option<(Instant, Instant)>,
        done: Instant,
    ) {
        if done < start {
            return;
        }
        // A request may straddle warmup. Clip each phase to the same origin.
        let prepare = layer.map_or(done, |(call, _)| call);
        self.samples.push(Sample {
            at: millis(wake, start),
            wake: millis(wake, due.max(start)),
            prepare: millis(prepare, wake.max(start)),
            display: layer.map(|(call, displayed)| millis(displayed, call.max(start))),
            flush: layer.map(|(_, displayed)| millis(done, displayed.max(start))),
        });
    }

    pub(super) fn report(self) -> serde_json::Value {
        let rows = self.samples;
        let slow = rows
            .iter()
            .filter(|s| {
                s.wake + s.prepare + s.display.unwrap_or_default() + s.flush.unwrap_or_default()
                    > 16.
            })
            .map(|s| {
                serde_json::json!({
                    "wakeAtMs": s.at, "wakeDelayMs": s.wake, "prepareMs": s.prepare,
                    "displayLayerMs": s.display, "flushMs": s.flush
                })
            })
            .collect::<Vec<_>>();
        serde_json::json!({
            "wakeDelayMs": summary(rows.iter().map(|s| s.wake).collect()),
            "prepareMs": summary(rows.iter().map(|s| s.prepare).collect()),
            "displayLayerMs": summary(rows.iter().filter_map(|s| s.display).collect()),
            "flushMs": summary(rows.iter().filter_map(|s| s.flush).collect()),
            "slow": slow,
        })
    }
}
