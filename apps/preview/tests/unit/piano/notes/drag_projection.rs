use crate::{
    document::wire::SourceNote,
    piano::notes::edit::{NoteChange, NoteGesture},
    piano::notes::transform::NoteAction,
    piano::paint::notes::visible_notes,
    playlist::actions::Clip,
    playlist::edit::{Drag, DragMode, ResourceKind},
    playlist::projection::project,
};
use gpui::{point, px};

fn clip() -> Clip {
    Clip {
        kind: ResourceKind::Pattern,
        id: "clip".into(),
        resource: "pattern".into(),
        track: "a".into(),
        start: 0.,
        source_offset: 1.25,
        length: 4.,
        enabled: true,
    }
}
fn drag(mode: DragMode) -> Drag {
    Drag {
        mode,
        kind: ResourceKind::Pattern,
        resource: "pattern".into(),
        clip: Some(("clip".into(), 0)),
        length: 4.,
        anchor: point(px(0.), px(0.)),
        offset: 0.,
        target: Some(("b".into(), 8.)),
        moved: true,
    }
}
#[test]
fn placement_move_copy_resize_and_resource_insertion_keep_actual_content() {
    let mut d = drag(DragMode::Move);
    let moved = project(vec![clip()], Some(&d));
    assert_eq!(moved.len(), 1);
    assert_eq!(moved[0].track, "b");
    assert_eq!(moved[0].start, 8.);
    assert_eq!(moved[0].resource, "pattern");
    assert_eq!(moved[0].id, "clip");
    d.mode = DragMode::Copy;
    let copied = project(vec![clip()], Some(&d));
    assert_eq!(copied.len(), 2);
    assert_eq!(copied[0].track, "a");
    assert_eq!(copied[1].track, "b");
    assert_ne!(copied[0].id, copied[1].id);
    assert_eq!(copied[0].resource, copied[1].resource);
    assert_eq!(copied[1].source_offset, 1.25);
    d.mode = DragMode::Resize;
    d.length = 2.;
    assert_eq!(project(vec![clip()], Some(&d))[0].length, 2.);
    d.clip = None;
    assert_eq!(project(vec![], Some(&d))[0].resource, "pattern");
    d.target = None;
    assert_eq!(
        project(vec![clip()], Some(&d))[0].start,
        0.,
        "invalid drop retains source"
    );
}
#[test]
fn notes_move_in_source_order_with_duplicate_resize_velocity_and_erase() {
    let note = |pitch, start| SourceNote {
        pitch,
        start,
        duration: 1.,
        velocity: 0.6,
        ..Default::default()
    };
    let source = vec![note(72, 2.), note(60, 0.), note(60, 0.)];
    let mut g = NoteGesture {
        select_after: true,
        site: "source".into(),
        placement: None,
        action: NoteAction::Move,
        pointer: point(px(0.), px(0.)),
        scroll: (0., 0.),
        changes: vec![NoteChange {
            index: Some(1),
            before: source[1].clone(),
            after: SourceNote {
                pitch: 61,
                start: 3.,
                duration: 2.,
                velocity: 0.8,
                ..Default::default()
            },
            selector: serde_json::Value::Null,
        }],
    };
    let moved = visible_notes(source.clone(), &[1].into(), Some(&g));
    assert_eq!(moved.len(), 3);
    assert_eq!(moved.iter().filter(|p| p.note == source[1]).count(), 1);
    assert_eq!(moved.last().unwrap().note, g.changes[0].after);
    assert!(moved.last().unwrap().selected);
    g.action = NoteAction::Duplicate;
    assert_eq!(
        visible_notes(source.clone(), &Default::default(), Some(&g)).len(),
        4
    );
    g.action = NoteAction::Erase;
    assert_eq!(
        visible_notes(source.clone(), &Default::default(), Some(&g)).len(),
        2
    );
}
#[test]
fn track_operations_omit_unmodified_boolean_fields() {
    let edit = crate::document::project_edit::ProjectEdit::Track {
        index: 2,
        enabled: None,
        mute: Some(true),
        solo: None,
    };
    assert_eq!(
        serde_json::to_value(edit).unwrap(),
        serde_json::json!({"kind":"track", "index":2, "mute":true})
    );
}

#[test]
fn sample_off_drag_projects_beat_width_under_tempo_changes() {
    use crate::playlist::projection::{length_at, project_with_tempo};
    use oxitone_core::{
        wire::{SampleClipSpec, TempoCurve, TempoSegment, TempoSync},
        Beat,
    };

    let mut p = crate::engine::tests::engine().current.unwrap();
    let pv = std::sync::Arc::get_mut(&mut p).unwrap();
    pv.plan.tempo = oxitone_transport::TempoMap::compile(
        &[
            TempoSegment {
                start_beat: Beat::ZERO,
                bpm: 120.0,
                curve: Some(TempoCurve::Step),
            },
            TempoSegment {
                start_beat: Beat::new(4, 1).unwrap(),
                bpm: 240.0,
                curve: Some(TempoCurve::Step),
            },
        ],
        48_000,
    )
    .unwrap();
    pv.snapshot.sample_clips.push(SampleClipSpec {
        id: "scl_off".into(),
        sample_id: "smp_one".into(),
        track_id: "trk_a".into(),
        start_beat: Beat::ZERO,
        duration_beats: None,
        source_offset_beats: None,
        gain: None,
        pan: None,
        rate: None,
        loop_spec: None,
        tempo_sync: Some(TempoSync::Off),
        stretch_algorithm: None,
        enabled: None,
    });
    // 24,000 frames @ 48 kHz = 0.5 s = 1 beat at 120 BPM, 2 beats at 240 BPM.
    pv.plan.samples.insert(
        "scl_off".into(),
        crate::engine::model::ViewSample {
            start: 0,
            end: 24_000,
            offset_frames: 0,
            loop_region: None,
            unit_beats: 1.,
            duration_beats: 1.,
        },
    );

    let item = Clip {
        kind: ResourceKind::Sample,
        id: "scl_off".into(),
        resource: "smp_one".into(),
        track: "trk_a".into(),
        start: 0.0,
        source_offset: 0.,
        length: 1.0,
        enabled: true,
    };
    assert!((length_at(pv, &item, "trk_a", 0.0) - 1.0).abs() < 1e-3);
    assert!((length_at(pv, &item, "trk_a", 4.0) - 2.0).abs() < 1e-3);
    let mut d = drag(DragMode::Move);
    d.kind = ResourceKind::Sample;
    d.resource = "smp_one".into();
    d.clip = Some(("scl_off".into(), 0));
    d.length = 1.0;
    d.target = Some(("trk_a".into(), 4.0));
    let projected = project_with_tempo(pv, vec![item.clone()], Some(&d));
    assert!((projected[0].length - 2.0).abs() < 1e-3);

    // A trimmed edge keeps the dragged length instead of growing back to the full content.
    d.mode = DragMode::TrimStart;
    d.target = Some(("trk_a".into(), 0.25));
    d.length = 0.75;
    let trimmed = project_with_tempo(pv, vec![item.clone()], Some(&d));
    assert_eq!((trimmed[0].start, trimmed[0].length), (0.25, 0.75));

    // An explicit beat length survives the move, as it does in the engine.
    pv.snapshot.sample_clips[0].duration_beats = Some(Beat::new(1, 1).unwrap());
    assert_eq!(length_at(pv, &item, "trk_a", 4.0), 1.0);

    // On a 60 BPM Track one local beat lasts a second: two beats at 120 BPM, four at 240.
    let mut keys = item;
    keys.kind = ResourceKind::Pattern;
    keys.track = "trk_keys".into();
    keys.length = 2.0;
    assert!((length_at(pv, &keys, "trk_keys", 4.0) - 4.0).abs() < 1e-3);
}
