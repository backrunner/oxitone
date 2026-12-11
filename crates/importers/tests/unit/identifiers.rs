use super::*;
use crate::ir::timing::format_beat_ts;
use oxitone_core::Beat;

#[test]
fn sanitizes_deduplicates_and_avoids_reserved_ts_words() {
    let mut scope = IdentifierScope::new();
    assert_eq!(scope.alloc("808 Kick!", "ch"), "ch808Kick");
    assert_eq!(scope.alloc("808 Kick!", "ch"), "ch808Kick2");
    assert_eq!(scope.alloc("default", "ch"), "defaultItem");
    assert_eq!(scope.alloc("   ", "bus"), "bus");
    assert_eq!(
        to_file_slug("Lead Synth #1 (Main)", "pat"),
        "lead-synth-1-main"
    );
}

#[test]
fn formats_rational_beats_without_triplet_drift() {
    assert_eq!(format_beat_ts(Beat::ZERO), "0");
    assert_eq!(format_beat_ts(Beat::new(4, 1).unwrap()), "4");
    assert_eq!(format_beat_ts(Beat::new(3, 4).unwrap()), "0.75");
    assert_eq!(format_beat_ts(Beat::new(1, 3).unwrap()), "1 / 3");
}
