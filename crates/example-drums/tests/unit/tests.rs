use super::*;

fn machine() -> Machine {
    let mut kit = Machine::new(48_000.0);
    kit.noise = 1;
    kit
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

#[test]
fn rapid_kick_and_snare_retriggers_carry_smoothly_without_step_clicks() {
    for pitch in [36u8, 38u8] {
        let mut kit = machine();
        kit.trigger(pitch, 1.0);
        let mut prev = [0.0_f32; 2];
        // Advance into the loud resonant peak of the booming drum body.
        let mut best_step = 0usize;
        let mut best_val = 0.0_f32;
        for i in 0..400 {
            let s = kit.tick();
            if i > 80 && s[0].abs() > best_val {
                best_val = s[0].abs();
                best_step = i;
            }
        }
        assert!(best_val > 0.15);

        let mut kit = machine();
        kit.trigger(pitch, 1.0);
        for _ in 0..=best_step {
            prev = kit.tick();
        }
        // Retrigger right at maximum membrane displacement!
        kit.trigger(pitch, 1.0);
        let first_after = kit.tick();
        let jump = (first_after[0] - prev[0]).abs();
        assert!(
            jump < 0.03,
            "retriggering active pad {pitch} dropped abruptly from {} to {} (jump={jump})",
            prev[0],
            first_after[0]
        );
    }
}

#[test]
fn initial_params_in_create_volume_smoothing_and_buffer_guards_work() {
    use oxitone_plugin::{
        abi::{OxiInitialParamV1, OxiParameterEventV1},
        NoteEvent,
    };

    let init = [
        OxiInitialParamV1 {
            parameter_index: 0,
            value: 0.25,
        },
        OxiInitialParamV1 {
            parameter_index: 2,
            value: 64.0,
        },
    ];
    let mut kit = Machine::from_initial(48_000.0, &init).unwrap();
    assert_eq!(kit.level, 0.25);
    assert_eq!(kit.current_level, 0.25);
    assert_eq!(kit.tone[0], 64.0);

    // Live volume step from 1.0 -> 0.0 during a booming kick tail must smooth over ~5 ms.
    kit.apply_param(0, 1.0, true).unwrap();
    kit.prepare(48_000.0, 256).unwrap();
    let mut left = [0.0_f32; 256];
    let mut right = [0.0_f32; 256];
    kit.process(&mut ProcessBlock {
        frames: 256,
        sample_rate: 48_000.0,
        inputs: &[],
        outputs: &mut [&mut left, &mut right],
        sidechain: None,
        notes: &[NoteEvent {
            frame_offset: 0,
            kind: NoteEventKind::NoteOn,
            pitch: 36,
            velocity: 1.0,
            event_token: 1,
        }],
        parameters: &[OxiParameterEventV1 {
            frame_offset: 120,
            parameter_index: 0,
            value: 0.0,
        }],
        transport: None,
    })
    .unwrap();
    assert!(
        (left[120] - left[119]).abs() < 0.04,
        "live volume cut clicked at frame 120: {} -> {}",
        left[119],
        left[120]
    );

    // Undersized output buffer fails closed; out-of-range event frame_offset >= frames is ignored safely.
    let mut short_l = [0.0_f32; 8];
    let mut short_r = [0.0_f32; 16];
    assert!(kit
        .process(&mut ProcessBlock {
            frames: 16,
            sample_rate: 48_000.0,
            inputs: &[],
            outputs: &mut [&mut short_l, &mut short_r],
            sidechain: None,
            notes: &[],
            parameters: &[],
            transport: None,
        })
        .is_err());

    let mut ok_l = [0.0_f32; 16];
    let mut ok_r = [0.0_f32; 16];
    assert!(kit
        .process(&mut ProcessBlock {
            frames: 16,
            sample_rate: 48_000.0,
            inputs: &[],
            outputs: &mut [&mut ok_l, &mut ok_r],
            sidechain: None,
            notes: &[NoteEvent {
                frame_offset: 99,
                kind: NoteEventKind::NoteOn,
                pitch: 36,
                velocity: 1.0,
                event_token: 2,
            }],
            parameters: &[OxiParameterEventV1 {
                frame_offset: 99,
                parameter_index: 0,
                value: 0.5,
            }],
            transport: None,
        })
        .is_ok());
}

#[test]
fn drum_hat_and_snare_noise_keep_consistent_rms_across_sample_rates() {
    for pitch in [38u8, 42u8, 46u8] {
        let measure_rms = |rate: f64| -> f64 {
            let mut kit = Machine::new(rate);
            kit.prepare(rate, 256).unwrap();
            kit.trigger(pitch, 0.9);
            let frames = (rate * 0.25) as usize;
            let mut sum_sq = 0.0;
            for _ in 0..frames {
                let [l, r] = kit.tick();
                let m = 0.5 * f64::from(l + r);
                assert!(l.abs() < 1.0 && r.abs() < 1.0, "clipped at {rate} Hz");
                sum_sq += m * m;
            }
            (sum_sq / frames as f64).sqrt()
        };
        let ref_rms = measure_rms(48_000.0);
        for rate in [44_100.0, 96_000.0, 192_000.0] {
            let rms = measure_rms(rate);
            let diff_db = 20.0 * (rms / ref_rms).log10();
            assert!(
                diff_db.abs() < 0.8,
                "pad {pitch} RMS drifted at {rate} Hz: {diff_db:.2} dB"
            );
        }
    }
}
