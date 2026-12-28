//! Audio callback for the buffered output path.
use super::*;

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

/// Buffered-mode pull closure: pure ring → output copy with zero-fill on
/// underrun (03 §线程模型: callback 输出静音、xruns++、transport 不停止).
pub(crate) fn make_buffered_pull(
    ring: Arc<SpscRing>,
    counters: Arc<RtCounters>,
    events: Arc<SpscQueue<DiagnosticEvent>>,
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
            EventProducer {
                queue: &events,
                drops: &counters.queue_drops,
            }
            .push(DiagnosticEvent::new(
                event_codes::UNDERRUN,
                Severity::Error,
                cursor,
                "ring underrun; slice muted, transport continues",
            ));
        }
    })
}
