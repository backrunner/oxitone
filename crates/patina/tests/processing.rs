use oxitone_patina::Patina;
use oxitone_plugin::{OxiParameterEventV1 as Param, Plugin, ProcessBlock};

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

fn render(
    fx: &mut Patina,
    block_size: usize,
    input: &[[f32; 2]],
    parameters: &[Param],
) -> Vec<[f32; 2]> {
    let frames = input.len();
    let in_l: Vec<f32> = input.iter().map(|s| s[0]).collect();
    let in_r: Vec<f32> = input.iter().map(|s| s[1]).collect();
    let mut out_l = vec![f32::NAN; frames];
    let mut out_r = vec![f32::NAN; frames];

    for start in (0..frames).step_by(block_size) {
        let end = (start + block_size).min(frames);
        let range = start as u32..end as u32;
        let block_params: Vec<Param> = parameters
            .iter()
            .filter(|e| range.contains(&e.frame_offset))
            .map(|e| Param {
                frame_offset: e.frame_offset - start as u32,
                ..*e
            })
            .collect();
        fx.process(&mut ProcessBlock {
            frames: end - start,
            sample_rate: 48_000.0,
            inputs: &[&in_l[start..end], &in_r[start..end]],
            outputs: &mut [&mut out_l[start..end], &mut out_r[start..end]],
            sidechain: None,
            notes: &[],
            parameters: &block_params,
            transport: None,
        })
        .unwrap();
    }

    out_l
        .into_iter()
        .zip(out_r)
        .inspect(|&(l, r)| {
            assert!(l.is_finite() && r.is_finite() && l.abs() <= 3.1 && r.abs() <= 3.1);
        })
        .map(|(l, r)| [l, r])
        .collect()
}

#[test]
fn reports_constant_pdc_latency_and_aligns_clean_dry_impulse() {
    let mut fx = Patina::default();
    fx.prepare(48_000.0, 128).unwrap();
    let latency = fx.latency_frames() as usize;
    assert_eq!(latency, 288);

    let mut input = vec![[0.0f32; 2]; 512];
    input[10] = [0.5, -0.25];
    let clean = [
        param(0, "driveMix", 0.0),
        param(0, "digitalMix", 0.0),
        param(0, "wow", 0.0),
        param(0, "flutter", 0.0),
        param(0, "dropout", 0.0),
        param(0, "timbreProfile", 0.0),
        param(0, "lowCutHz", 20.0),
        param(0, "highCutHz", 20_000.0),
        param(0, "noiseLevel", 0.0),
        param(0, "monoLowHz", 20.0),
        param(0, "width", 1.0),
    ];
    let out = render(&mut fx, 64, &input, &clean);
    let target_idx = 10 + latency;
    assert!((out[target_idx][0] - 0.5).abs() < 1e-3);
    assert!((out[target_idx][1] + 0.25).abs() < 1e-3);
    assert_eq!(fx.latency_frames() as usize, latency);
}

#[test]
fn arbitrary_block_splits_are_bit_identical_with_all_six_modules_automated() {
    let frames = 6_000;
    let input: Vec<[f32; 2]> = (0..frames)
        .map(|n| {
            let t = n as f64 / 48_000.0;
            let l = (std::f64::consts::TAU * 110.0 * t).sin() * 0.45
                + (std::f64::consts::TAU * 880.0 * t).sin() * 0.25;
            let r = (std::f64::consts::TAU * 110.0 * t + 0.7).sin() * 0.45
                + (std::f64::consts::TAU * 1320.0 * t).cos() * 0.22;
            [l as f32, r as f32]
        })
        .collect();

    let params = [
        param(0, "driveMode", 0.0),
        param(0, "driveDb", 12.0),
        param(0, "digitalMix", 0.55),
        param(0, "bits", 9.5),
        param(0, "rateHz", 14_000.0),
        param(0, "jitter", 0.3),
        param(0, "wow", 0.35),
        param(0, "flutter", 0.2),
        param(0, "dropout", 0.5),
        param(0, "timbreProfile", 2.0),
        param(0, "noiseLevel", 0.25),
        param(127, "driveMode", 2.0),
        param(913, "timbreProfile", 3.0),
        param(2048, "width", 0.4),
        param(4100, "digitalMode", 2.0),
    ];

    let mut ref_fx = Patina::default();
    ref_fx.prepare(48_000.0, 8192).unwrap();
    let expected = render(&mut ref_fx, 6_000, &input, &params);

    for size in [1, 37, 128, 512] {
        let mut fx = Patina::default();
        fx.prepare(48_000.0, size as u32).unwrap();
        assert_eq!(
            expected,
            render(&mut fx, size, &input, &params),
            "mismatch at block {size}"
        );
    }
}

#[test]
fn tail_exhausts_to_zero_and_reset_restores_deterministic_state() {
    let mut fx = Patina::default();
    fx.prepare(48_000.0, 128).unwrap();
    let burst: Vec<[f32; 2]> = (0..512)
        .map(|n| {
            let v = if n < 256 {
                0.6 * (n as f32 * 0.15).sin()
            } else {
                0.0
            };
            [v, -v]
        })
        .collect();
    let settings = [param(0, "noiseLevel", 0.35), param(0, "noiseFollow", 1.0)];
    let first = render(&mut fx, 64, &burst, &settings);
    assert!(fx.tail_frames() > 0);

    let silence = vec![[0.0f32; 2]; 12_000];
    let tail_out = render(&mut fx, 128, &silence, &[]);
    assert_eq!(fx.tail_frames(), 0);
    assert!(tail_out[11_000..].iter().all(|&f| f == [0.0, 0.0]));

    fx.reset();
    assert_eq!(fx.tail_frames(), 0);
    let replay = render(&mut fx, 64, &burst, &[]);
    assert_eq!(first, replay);

    // Free-running background noise (`noiseFollow = 0`) must NOT hold `tail_frames()` non-zero
    // indefinitely once input audio has ceased.
    fx.reset();
    render(
        &mut fx,
        64,
        &burst,
        &[param(0, "noiseLevel", 0.4), param(0, "noiseFollow", 0.0)],
    );
    assert!(fx.tail_frames() > 0);
    render(&mut fx, 128, &silence, &[]);
    assert_eq!(fx.tail_frames(), 0);
}

#[test]
fn width_zero_collapses_output_to_mono_and_mono_low_centers_sub_bass() {
    let mut fx = Patina::default();
    fx.prepare(48_000.0, 128).unwrap();
    let input: Vec<[f32; 2]> = (0..4096)
        .map(|n| {
            let sub = (std::f64::consts::TAU * 55.0 * n as f64 / 48_000.0).sin() as f32;
            [sub * 0.7, -sub * 0.3]
        })
        .collect();
    let mono_out = render(
        &mut fx,
        128,
        &input,
        &[
            param(0, "width", 0.0),
            param(0, "noiseLevel", 0.3),
            param(0, "noiseFollow", 0.0),
        ],
    );
    assert!(mono_out.iter().all(|f| (f[0] - f[1]).abs() < 1e-6));

    fx.reset();
    let sub_focused = render(
        &mut fx,
        128,
        &input,
        &[
            param(0, "width", 1.0),
            param(0, "monoLowHz", 450.0),
            param(0, "noiseLevel", 0.0),
            param(0, "wow", 0.0),
            param(0, "flutter", 0.0),
            param(0, "driveMix", 0.0),
        ],
    );
    let side_rms: f64 = (sub_focused[2048..]
        .iter()
        .map(|f| {
            let s = f64::from(f[0] - f[1]) * 0.5;
            s * s
        })
        .sum::<f64>()
        / 2048.0)
        .sqrt();
    assert!(
        side_rms < 0.08,
        "55 Hz side energy was not centered by monoLowHz: {side_rms}"
    );
}
