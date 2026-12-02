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
