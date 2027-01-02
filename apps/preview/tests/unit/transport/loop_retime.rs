use super::moved_loop_start;
use crate::engine::tests::engine;

#[test]
fn a_tempo_edit_moves_only_the_loops_whose_beats_changed_frames() {
    // The fixture runs at 120 BPM and steps to 240 at beat 8.
    let before = engine().current.unwrap();
    let mut after = engine().current.unwrap();
    assert_eq!(moved_loop_start(&before, &after, (4., 8.)), None);

    let edited = std::sync::Arc::get_mut(&mut after).unwrap();
    let mut map = edited.snapshot.tempo_map.clone();
    map[1].bpm = 60.;
    edited.plan.tempo = oxitone_transport::TempoMap::compile(&map, 48_000).unwrap();
    // The edit starts at beat 8, so an earlier loop keeps its frames.
    assert_eq!(moved_loop_start(&before, &after, (4., 8.)), None);
    assert_eq!(
        moved_loop_start(&before, &after, (9., 12.)),
        Some(5 * 48_000)
    );
}
