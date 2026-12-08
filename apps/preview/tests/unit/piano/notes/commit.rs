use super::*;
#[test]
fn restored_selection_tracks_reordering_duplicates_and_signed_zero() {
    let note = SourceNote {
        pitch: 60,
        start: 0.,
        duration: 1.,
        velocity: 0.5,
        ..Default::default()
    };
    let mut second = note.clone();
    second.pitch = 64;
    let outputs: Vec<_> = [second.clone(), note.clone(), note.clone()]
        .into_iter()
        .map(|note| SourceOutput {
            note,
            select: serde_json::Value::Null,
        })
        .collect();
    let mut changed = note.clone();
    changed.start = -0.;
    let changes: Vec<_> = [changed, second, note]
        .into_iter()
        .map(|after| NoteChange {
            index: None,
            before: after.clone(),
            after,
            selector: serde_json::Value::Null,
        })
        .collect();
    assert_eq!(
        selection_indices(&outputs, &changes),
        BTreeSet::from([0, 1, 2])
    );
}
