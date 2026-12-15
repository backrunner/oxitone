use super::{TextureParams, TextureStage};

#[test]
fn follow_input_stays_silent_on_zero_envelope_and_free_running_emits_texture() {
    let mut stage = TextureStage::default();
    stage.prepare(48_000.0);

    let followed = TextureParams {
        kind: 0,
        level: 0.8,
        follow: 1.0,
        tone: 0.0,
    };
    for _ in 0..256 {
        assert_eq!(stage.generate(0.0, &followed), [0.0, 0.0]);
    }

    for kind in 0..=3 {
        stage.reset();
        let free = TextureParams {
            kind,
            level: 0.6,
            follow: 0.0,
            tone: 0.2,
        };
        let mut energy_l = 0.0;
        let mut diff_lr = 0.0;
        for _ in 0..4800 {
            let y = stage.generate(0.0, &free);
            energy_l += y[0] * y[0];
            diff_lr += (y[0] - y[1]).abs();
        }
        assert!(energy_l > 1e-4, "texture kind {kind} produced no energy");
        assert!(
            diff_lr > 1e-3,
            "texture kind {kind} had identical L/R noise"
        );
    }
}

fn pink_octave_power_db(pc: &super::PinkCoeffs, rate: f64, f_lo: f64, f_hi: f64) -> f64 {
    // Integrate exact unwarped physical PSD `|H(e^{j 2*pi*f/rate})|^2 * (1/3) / rate` over `[f_lo, f_hi]`.
    let steps = 256usize;
    let df = (f_hi - f_lo) / steps as f64;
    let mut energy = 0.0;
    for i in 0..steps {
        let f = f_lo + (i as f64 + 0.5) * df;
        let w = std::f64::consts::TAU * f / rate;
        let (sin_w, cos_w) = w.sin_cos();
        let (mut re, mut im) = (0.0, 0.0);
        for k in 0..4 {
            let p = pc.p[k];
            let g = pc.g[k] * 0.22;
            // g / (1 - p * (cos_w - j * sin_w)) = g / ((1 - p*cos_w) + j*(p*sin_w))
            let den_re = 1.0 - p * cos_w;
            let den_im = p * sin_w;
            let den_sq = den_re * den_re + den_im * den_im;
            re += g * den_re / den_sq;
            im -= g * den_im / den_sq;
        }
        let mag_sq = re * re + im * im;
        energy += mag_sq * (2.0 / (3.0 * rate)) * df;
    }
    10.0 * energy.log10()
}

#[test]
fn pink_noise_and_vinyl_rumble_are_sample_rate_invariant_up_to_192khz() {
    let rates = [44_100.0, 48_000.0, 96_000.0, 192_000.0];
    let pc_ref = super::PinkCoeffs::for_rate(48_000.0);
    let ref_octaves: [f64; 5] = [
        pink_octave_power_db(&pc_ref, 48_000.0, 125.0, 250.0),
        pink_octave_power_db(&pc_ref, 48_000.0, 500.0, 1_000.0),
        pink_octave_power_db(&pc_ref, 48_000.0, 2_000.0, 4_000.0),
        pink_octave_power_db(&pc_ref, 48_000.0, 5_000.0, 10_000.0),
        pink_octave_power_db(&pc_ref, 48_000.0, 10_000.0, 20_000.0),
    ];

    let measure_rumble_rms = |rate: f64| -> f64 {
        let frames = (rate * 2.0) as usize;
        let skip = (rate * 0.15) as usize;
        let mut cn = super::ChannelNoise::new(super::SEED_L);
        let rumble_c = 1.0 - (-std::f64::consts::TAU * 45.0 / rate).exp();
        let ref_rc = 1.0 - (-std::f64::consts::TAU * 45.0 / 48_000.0).exp();
        let rumble_drive = ((2.0 - rumble_c) / rumble_c * (ref_rc / (2.0 - ref_rc))).sqrt();
        let mut sum_sq = 0.0;
        for i in 0..frames {
            let w = cn.next_white();
            cn.rumble_lp += rumble_c * (w * rumble_drive - cn.rumble_lp);
            if i >= skip {
                sum_sq += cn.rumble_lp * cn.rumble_lp;
            }
        }
        (sum_sq / (frames - skip) as f64).sqrt()
    };
    let ref_rumble = measure_rumble_rms(48_000.0);

    for &rate in &rates {
        let pc = super::PinkCoeffs::for_rate(rate);
        let octs = [
            pink_octave_power_db(&pc, rate, 125.0, 250.0),
            pink_octave_power_db(&pc, rate, 500.0, 1_000.0),
            pink_octave_power_db(&pc, rate, 2_000.0, 4_000.0),
            pink_octave_power_db(&pc, rate, 5_000.0, 10_000.0),
            pink_octave_power_db(&pc, rate, 10_000.0, 20_000.0),
        ];
        // Ideal 1/f pink noise has equal power per octave across 125 Hz .. 20 kHz.
        let spread = octs.iter().copied().fold(f64::NEG_INFINITY, f64::max)
            - octs.iter().copied().fold(f64::INFINITY, f64::min);
        assert!(
            spread < 1.8,
            "pink octave power spread too wide at {rate} Hz: {spread:.2} dB ({octs:?})"
        );
        for (band, (&db, &ref_db)) in octs.iter().zip(ref_octaves.iter()).enumerate() {
            assert!(
                (db - ref_db).abs() < 1.2,
                "pink band {band} at {rate} Hz drifted from 48 kHz: {:.2} dB vs {:.2} dB",
                db,
                ref_db
            );
        }

        let rumble = measure_rumble_rms(rate);
        let rumble_err_db = 20.0 * (rumble / ref_rumble).log10();
        assert!(
            rumble_err_db.abs() < 0.7,
            "vinyl rumble RMS drifted at {rate} Hz: {rumble_err_db:.2} dB"
        );
    }
}
