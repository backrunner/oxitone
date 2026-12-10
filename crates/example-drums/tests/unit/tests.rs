use super::*;

fn machine() -> Machine {
    Machine {
        voices: [Voice::default(); 4],
        rate: 48_000.0,
        level: 0.8,
        decay: 1.0,
        noise: 1,
        tone: [48.0, 130.0, 0.0, 185.0, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0],
    }
}

#[test]
fn all_pads_are_audible_finite_and_end_in_silence() {
    for pitch in [36, 38, 42, 46] {
        let mut kit = machine();
        kit.trigger(pitch, 0.8);
        let mut energy = 0.0;
        for _ in 0..48_000 {
            for sample in kit.tick() {
                assert!(sample.is_finite());
                energy += f64::from(sample).powi(2);
            }
        }
        assert!(energy > 0.1);
        assert_eq!(kit.tick(), [0.0, 0.0]);
    }
}

#[test]
fn closed_hat_chokes_open_hat_and_reset_preserves_parameters() {
    let mut kit = machine();
    kit.level = 0.3;
    kit.decay = 1.5;
    kit.trigger(46, 1.0);
    kit.tick();
    assert!(kit.voices[3].remaining > 0);
    kit.trigger(42, 1.0);
    assert_eq!(kit.voices[3].remaining, 240);
    for _ in 0..240 {
        kit.tick();
    }
    assert_eq!(kit.voices[3].remaining, 0);
    kit.reset_state();
    let render = |kit: &mut Machine| {
        kit.trigger(38, 1.0);
        std::array::from_fn::<_, 512, _>(|_| kit.tick())
    };
    let first = render(&mut kit);
    kit.reset_state();
    assert_eq!(first, render(&mut kit));
    assert_eq!((kit.level, kit.decay), (0.3, 1.5));
}

#[test]
fn parameter_events_tune_the_rendered_drum_bodies_in_hz() {
    use oxitone_plugin::{abi::OxiParameterEventV1, NoteEvent};
    for (pad, index, hz) in [(36, 2, 48.0), (36, 2, 72.0), (38, 5, 185.0), (38, 5, 295.0)] {
        let mut kit = machine();
        let mut left = [0.0; 4096];
        let mut right = [0.0; 4096];
        kit.process(&mut ProcessBlock {
            frames: left.len(),
            sample_rate: kit.rate,
            inputs: &[],
            outputs: &mut [&mut left, &mut right],
            sidechain: None,
            notes: &[NoteEvent {
                frame_offset: 0,
                kind: NoteEventKind::NoteOn,
                pitch: pad,
                velocity: 1.0,
                event_token: 0,
            }],
            parameters: &[
                OxiParameterEventV1 {
                    frame_offset: 0,
                    parameter_index: index,
                    value: hz,
                },
                OxiParameterEventV1 {
                    frame_offset: 0,
                    parameter_index: 3,
                    value: 0.0,
                },
            ],
            transport: None,
        })
        .unwrap();
        // Find the strongest resolved low-frequency mode in the actual output.
        let power = |frequency: u32| {
            let step = std::f64::consts::TAU * f64::from(frequency) / kit.rate;
            let (mut re, mut im) = (0.0, 0.0);
            for (i, &sample) in left.iter().enumerate() {
                let (sin, cos) = (step * i as f64).sin_cos();
                re += f64::from(sample) * cos;
                im += f64::from(sample) * sin;
            }
            re * re + im * im
        };
        let (peak, _) = (8..=320)
            .map(|f| (f, power(f)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        assert!(
            (f64::from(peak) - hz).abs() <= 2.0,
            "pad {pad}: {peak} Hz, expected {hz}"
        );
    }
}
