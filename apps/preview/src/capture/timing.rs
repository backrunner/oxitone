//! Wall-clock cadence only for opt-in captures. Audio frames determine a take's end.
use crate::{app::preview::Preview, transport::playback::frame};
use std::{ops::Range, time::Duration};

pub(super) struct Timing {
    pub ticks: usize,
    pub interval: Duration,
    beats: Option<Range<u32>>,
}

fn range(text: &str) -> Option<Range<u32>> {
    let (from, to) = text.split_once("..")?;
    let beats = from.parse::<u32>().ok()?..to.parse::<u32>().ok()?;
    (!beats.is_empty()).then_some(beats)
}

pub(super) fn revision() -> u64 {
    std::env::var("OXITONE_PREVIEW_CAPTURE_REVISION")
        .ok()
        .map(|v| v.parse::<u64>().expect("capture revision must be u64"))
        .unwrap_or(1)
}

impl Timing {
    pub fn read(multi_stage: bool, watch: bool) -> Self {
        let beats = std::env::var("OXITONE_PREVIEW_CAPTURE_BEATS")
            .ok()
            .map(|text| {
                assert!(
                    !multi_stage
                        && !watch
                        && std::env::var("OXITONE_PREVIEW_CAPTURE_LAYOUT").as_deref()
                            == Ok("performance"),
                    "beat ranges require a dedicated performance capture"
                );
                range(&text).expect("expected an increasing beat range, for example 32..40")
            });
        let revision = std::env::var_os("OXITONE_PREVIEW_CAPTURE_REVISION").is_some();
        Self::new(beats, multi_stage, watch || revision)
    }

    fn new(beats: Option<Range<u32>>, multi_stage: bool, wait: bool) -> Self {
        // On a desktop without a display link, drive presentation often enough
        // to show the transport updates from the existing 33 ms UI poll.
        let (ticks, interval) = if beats.is_some() {
            (5000, 12)
        } else if multi_stage {
            (900, 100)
        } else if wait {
            (600, 100)
        } else {
            (150, 100)
        };
        Self {
            ticks,
            interval: Duration::from_millis(interval),
            beats,
        }
    }

    pub fn start(&self) -> f64 {
        // "Open water" is the default screenshot cue in Glass Harbor.
        self.beats.as_ref().map_or(32., |b| f64::from(b.start))
    }

    pub fn reached(&self, view: &Preview) -> bool {
        self.beats.as_ref().is_none_or(|b| {
            view.playback.playing
                && view
                    .project
                    .as_ref()
                    .is_some_and(|p| view.playback.audible >= frame(p, f64::from(b.end)))
        })
    }
}

#[cfg(test)]
#[path = "../../tests/unit/capture/timing.rs"]
mod tests;
