//! Audio callback for the buffered output path.
use super::*;

/// Buffered-mode pull closure: pure ring → output copy with zero-fill on
/// underrun (03 §线程模型: callback 输出静音、xruns++、transport 不停止).
pub(crate) fn make_buffered_pull(
    ring: Arc<SpscRing>,
    counters: Arc<RtCounters>,
    events: Arc<SpscQueue<DiagnosticEvent>>,
    mirror: Arc<TransportMirror>,
    wake: Option<Arc<WorkerWake>>,
) -> Pull {
    Box::new(move |out: &mut [f32]| {
        let channels = ring.channels();
        let frames = out.len() / channels;
        let got = ring.read_frames(out);
        if let Some(wake) = &wake {
            wake.notify_if_parked();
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
