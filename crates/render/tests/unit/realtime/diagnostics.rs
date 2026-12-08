use super::*;

#[test]
fn event_truncates_long_messages() {
    let event = DiagnosticEvent::new("X", Severity::Warning, 7, &"a".repeat(500));
    assert_eq!(event.message().len(), MESSAGE_LEN);
    assert_eq!(event.frame, 7);
}

#[test]
fn histogram_percentiles() {
    let counters = RtCounters::new();
    for _ in 0..90 {
        counters.record_block_time(100);
    }
    for _ in 0..10 {
        counters.record_block_time(1_000_000);
    }
    assert_eq!(counters.block_time_percentile(50.0), 128);
    assert_eq!(counters.block_time_percentile(99.0), 1 << 20);
    assert_eq!(counters.block_time_max(), 1 << 20);
}
