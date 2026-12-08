use super::*;
#[test]
fn sysex_fan_in_owns_each_payload_and_rejects_overflow_before_mutation() {
    let mut state = MidiState::default();
    let mut bytes = [0x7d; 4096];
    bytes[0] = 0xf0;
    bytes[4095] = 0xf7;
    let data = oxitone_core::midi_bytes::MidiBytes {
        offset: 0,
        length: 4096,
    };
    let event = MidiEvent {
        frame_offset: 13,
        message: MidiMessage::SysEx(data),
    };
    for _ in 0..4 {
        state.stage(&[event], &bytes, 128).unwrap();
    }
    assert!(state.controls_parameters);
    for (i, event) in state.input.iter().enumerate() {
        let MidiMessage::SysEx(data) = event.message else {
            panic!("lost SysEx")
        };
        assert_eq!(data.offset, i as u32 * 4096);
        assert_eq!(data.get(&state.input_payload).unwrap(), bytes);
    }
    assert_eq!(
        state.stage(&[event], &bytes, 128).unwrap_err().code,
        "BudgetExceeded"
    );
    assert_eq!(state.input.len(), 4);
    assert_eq!(state.input_payload.len(), MAX_MIDI_PAYLOAD_BYTES);
    state
        .receive(&[Event::SysEx { frame: 13, data }], &bytes)
        .unwrap();
    state.clear();
    assert!(state.input_payload.is_empty() && state.output_payload.is_empty());
    bytes[1] = 0xff;
    assert!(state.stage(&[event], &bytes, 128).is_err());
    assert!(state.input.is_empty() && state.input_payload.is_empty());
}
#[test]
fn fan_in_is_atomic_and_reset_removes_stale_output() {
    let mut state = MidiState::default();
    let event = MidiEvent {
        frame_offset: 127,
        message: MidiMessage::Channel([0x80, 60, 0]),
    };
    state.stage(&[event; MAX_MIDI_EVENTS], &[], 128).unwrap();
    assert_eq!(
        state.stage(&[event], &[], 128).unwrap_err().code,
        "BudgetExceeded"
    );
    assert_eq!(state.input.len(), MAX_MIDI_EVENTS);
    assert_eq!(state.input.capacity(), MAX_MIDI_EVENTS);
    state
        .receive(
            &[Event::Midi {
                frame: 127,
                message: [0x80, 60, 0],
            }],
            &[],
        )
        .unwrap();
    assert_eq!(state.output, [event]);
    state.clear();
    assert!(state.input.is_empty() && state.output.is_empty());
    assert!(state.stage(&[event], &[], 127).is_err());
    assert!(state.input.is_empty());
}
