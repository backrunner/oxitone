use oxitone_patina::Patina;
use oxitone_plugin::{
    NoteEvent, NoteEventKind, OxiParameterEventV1 as Param, Plugin, ProcessBlock,
};

fn param(frame_offset: u32, id: &str, value: f64) -> Param {
    let index = Patina::META
        .params_slice()
        .iter()
        .position(|p| p.id().to_bytes() == id.as_bytes())
        .unwrap();
    Param {
        frame_offset,
        parameter_index: index as u32,
        value,
    }
}

#[test]
fn invalid_prepare_notes_or_bad_parameters_fail_closed() {
    let mut fx = Patina::default();
    assert!(fx.prepare(f64::NAN, 128).is_err());
    assert!(fx.prepare(48_000.0, 0).is_err());
    fx.prepare(48_000.0, 64).unwrap();

    let note = NoteEvent {
        frame_offset: 0,
        kind: NoteEventKind::NoteOn,
        pitch: 60,
        velocity: 0.8,
        event_token: 1,
    };
    assert!(fx
        .process(&mut ProcessBlock {
            frames: 16,
            sample_rate: 48_000.0,
            inputs: &[&[0.0; 16], &[0.0; 16]],
            outputs: &mut [&mut [0.0; 16], &mut [0.0; 16]],
            sidechain: None,
            notes: &[note],
            parameters: &[],
            transport: None,
        })
        .is_err());

    let mut bad = param(0, "driveDb", 6.0);
    bad.parameter_index = 999;
    for ev in [bad, param(0, "driveDb", f64::NAN)] {
        assert!(fx
            .process(&mut ProcessBlock {
                frames: 16,
                sample_rate: 48_000.0,
                inputs: &[&[0.0; 16], &[0.0; 16]],
                outputs: &mut [&mut [0.0; 16], &mut [0.0; 16]],
                sidechain: None,
                notes: &[],
                parameters: &[ev],
                transport: None,
            })
            .is_err());
    }
}

#[test]
fn non_finite_audio_inputs_sanitize_to_finite_output_and_recover_without_reset() {
    let mut fx = Patina::default();
    fx.prepare(48_000.0, 64).unwrap();
    let active = [
        param(0, "driveMix", 1.0),
        param(0, "wow", 0.4),
        param(0, "flutter", 0.3),
        param(0, "digitalMix", 0.8),
        param(0, "timbreProfile", 2.0),
        param(0, "noiseLevel", 0.3),
        param(0, "noiseFollow", 1.0),
    ];
    let mut in_l = [0.25f32; 64];
    let mut in_r = [-0.25f32; 64];
    in_l[8] = f32::NAN;
    in_r[8] = f32::INFINITY;
    in_l[19] = f32::NEG_INFINITY;
    in_r[19] = f32::NAN;

    let mut out_l = [0.0f32; 64];
    let mut out_r = [0.0f32; 64];
    fx.process(&mut ProcessBlock {
        frames: 64,
        sample_rate: 48_000.0,
        inputs: &[&in_l, &in_r],
        outputs: &mut [&mut out_l, &mut out_r],
        sidechain: None,
        notes: &[],
        parameters: &active,
        transport: None,
    })
    .unwrap();
    assert!(out_l.iter().chain(&out_r).all(|x| x.is_finite()));

    let mut recovered_energy = false;
    for block in 0..8 {
        let clean_l: [f32; 64] =
            std::array::from_fn(|i| (((block * 64 + i) as f32) * 0.1).sin() * 0.4);
        let clean_r: [f32; 64] = std::array::from_fn(|i| -clean_l[i]);
        fx.process(&mut ProcessBlock {
            frames: 64,
            sample_rate: 48_000.0,
            inputs: &[&clean_l, &clean_r],
            outputs: &mut [&mut out_l, &mut out_r],
            sidechain: None,
            notes: &[],
            parameters: &[],
            transport: None,
        })
        .unwrap();
        assert!(out_l.iter().chain(&out_r).all(|x| x.is_finite()));
        if block >= 5 && out_l.iter().any(|x| x.abs() > 0.05) {
            recovered_energy = true;
        }
    }
    assert!(recovered_energy);
}
