use super::*;
use oxitone_plugin::NoteEventKind;

#[test]
fn consecutive_steals_with_zero_attack_crossfade_instead_of_summing() {
    let params = Controls {
        attack: 0.0,
        ..Controls::default()
    };
    let event = NoteEvent {
        frame_offset: 0,
        pitch: 60,
        velocity: 1.0,
        event_token: 1,
        kind: NoteEventKind::NoteOn,
    };
    let mut held = [0.5; 4];
    for _ in 0..128 {
        let mut voice = Voice::new(&event, &params, 192000.0, Some(held));
        assert_eq!(voice.tick(&params, 192000.0, 1.0), held);
        for _ in 1..4 {
            held = voice.tick(&params, 192000.0, 1.0);
            assert!(held.iter().all(|s| s.abs() < 1.51));
        }
    }
}
