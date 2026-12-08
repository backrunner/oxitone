use super::*;
use oxitone_graph::abi::NoteEventKind;

#[test]
fn splits_at_event_offsets_with_params_before_notes() {
    let notes = [
        NoteEvent {
            frame_offset: 4,
            kind: NoteEventKind::NoteOn,
            pitch: 60,
            velocity: 1.0,
            event_token: 1,
        },
        NoteEvent {
            frame_offset: 4,
            kind: NoteEventKind::NoteOff,
            pitch: 60,
            velocity: 1.0,
            event_token: 1,
        },
    ];
    let params = [ParameterEvent {
        frame_offset: 4,
        parameter_id: "level",
        value: 0.5,
    }];
    let mut order = Vec::new();
    let mut segments = Vec::new();
    walk_block(8, &notes, &params, |step| match step {
        Walk::Parameters(_) => order.push("p"),
        Walk::Notes(n) => order.push(if n.len() == 2 { "n2" } else { "n1" }),
        Walk::Render(offset, len) => segments.push((offset, len)),
    });
    assert_eq!(order, ["p", "n2"]);
    assert_eq!(segments, [(0, 4), (4, 4)]);
}
