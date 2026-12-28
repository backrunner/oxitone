//! Audio callback for the buffered output path.
use super::*;
use crate::realtime::diagnostics::Underrun;

/// The callback and producer must agree on the space needed for a full
/// project block at this device rate, including converter headroom.
pub(super) fn write_requirement(block: usize, converter: Option<&ResamplerPair>) -> usize {
    block + if converter.is_some() { SRC_SLACK } else { 0 }
}

/// The threshold belongs to this output chain. A device change installs a
/// new pull closure and may use a different ratio or bypass conversion.
pub(crate) struct PullWake {
    token: Arc<WorkerWake>,
    required: usize,
}

impl PullWake {
    pub(crate) fn new(
        token: &Arc<WorkerWake>,
        block: usize,
        converter: Option<&ResamplerPair>,
    ) -> Self {
        Self {
            token: token.clone(),
            required: write_requirement(block, converter),
        }
    }

    #[inline]
    fn after_read(&self, ring: &SpscRing, consumed: usize) {
        // A full block already guarantees a wake is worth attempting.
        // Smaller pulls can accumulate across multiple device callbacks.
        if consumed >= self.required || ring.available_to_write_frames() >= self.required {
            self.token.notify_if_parked();
        }
    }
}

/// Copy available frames and silence only the missing suffix on underrun.
/// The transport continues running.
pub(in crate::realtime) fn make_buffered_pull(
    ring: Arc<SpscRing>,
    counters: Arc<RtCounters>,
    events: Arc<SpscQueue<Underrun>>,
    mirror: Arc<TransportMirror>,
    wake: Option<PullWake>,
) -> Pull {
    Box::new(move |out: &mut [f32]| {
        let channels = ring.channels();
        let frames = out.len() / channels;
        let got = ring.read_frames(out);
        if let Some(wake) = &wake {
            wake.after_read(&ring, got);
        }
        if got < frames {
            out[got * channels..].fill(0.0);
            counters.xruns.fetch_add(1, Ordering::Relaxed);
            let (_, cursor) = mirror.load();
            let (generation, channel) = mirror.busiest();
            let event = Underrun {
                frame: cursor,
                requested: frames,
                missing: frames - got,
                generation,
                channel,
            };
            if events.push(event).is_err() {
                counters.queue_drops.fetch_add(1, Ordering::Relaxed);
            }
        }
    })
}
