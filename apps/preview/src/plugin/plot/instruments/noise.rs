//! Spectral tilt + filter magnitude response and envelope plot for `oxitone.noise@1.0.0`.
use oxitone_dsp::biquad::{design, BiquadKind};

use crate::plugin::plot::dispatch::{Input, Plot, Trace};
use crate::plugin::plot::response_view::response_db;

pub fn build(p: &Input<'_>) -> Vec<Plot> {
    vec![spectrum_plot(p), envelope_plot(p)]
}

fn db_to_y(db: f64) -> f64 {
    ((24.0 - db) / 60.0).clamp(0.0, 1.0)
}

fn spectrum_plot(p: &Input<'_>) -> Plot {
    let color = (p.v("color").round() as usize).min(5);
    let color_names = ["White", "Pink", "Brown", "Blue", "Violet", "Crackle"];
    let cutoff = p
        .v("filter.cutoff")
        .clamp(10.0, (p.sample_rate * 0.49).max(20.0));
    let mode = (p.v("filter.type").round() as usize).min(2);
    let kind = [
        BiquadKind::Lowpass,
        BiquadKind::Highpass,
        BiquadKind::Bandpass,
    ][mode];
    let q = 0.5 + 9.5 * p.v("filter.resonance").clamp(0.0, 1.0);
    let coeffs = design(kind, p.sample_rate.max(8000.0), cutoff, q, 0.0);

    let mut plot = Plot::new(
        "Noise spectrum & filter",
        format!("{} · {cutoff:.0} Hz", color_names[color]),
    );
    p.frequency_axis(&mut plot);
    plot.y = vec![
        (0.0, "+24 dB".into()),
        (0.4, "0 dB".into()),
        (1.0, "-36 dB".into()),
    ];
    plot.baseline = db_to_y(0.0) as f32;
    plot.curve("Color tilt", 1, |x| {
        db_to_y(oxitone_instruments::noise::color_tilt_db(color, p.hz(x)))
    });
    plot.curve("Filtered output", 0, |x| {
        let hz = p.hz(x);
        let total = oxitone_instruments::noise::color_tilt_db(color, hz)
            + response_db(coeffs, hz, p.sample_rate.max(8000.0));
        db_to_y(total)
    });
    plot
}

fn envelope_plot(p: &Input<'_>) -> Plot {
    let (aa, ad, asus, ar) = (
        p.v("amp.attack").max(0.0),
        p.v("amp.decay").max(0.0),
        p.v("amp.sustain").clamp(0.0, 1.0),
        p.v("amp.release").max(0.0),
    );
    let (fa, fd, fsus, fr) = (
        p.v("filterEnv.attack").max(0.0),
        p.v("filterEnv.decay").max(0.0),
        p.v("filterEnv.sustain").clamp(0.0, 1.0),
        p.v("filterEnv.release").max(0.0),
    );
    let amp_total = aa + ad + ar;
    let filt_total = fa + fd + fr;
    let hold = amp_total.max(filt_total).max(0.1) * 0.3;
    let note_off_t = aa.max(fa) + ad.max(fd) + hold;
    let end = (note_off_t + ar.max(fr)).max(0.001);

    let mut plot = Plot::new("Amp & filter envelopes", "ADSR comparison");
    plot.x = vec![(0.0, "0".into()), (1.0, format!("{end:.2} s"))];
    plot.y = vec![(0.0, "1".into()), (0.5, "0.5".into()), (1.0, "0".into())];
    plot.traces.push(Trace {
        label: "Amp".into(),
        color: 0,
        points: [
            (0.0, 0.0),
            (aa, 1.0),
            (aa + ad, asus),
            (note_off_t, asus),
            ((note_off_t + ar).min(end), 0.0),
        ]
        .map(|(t, y)| ((t / end).clamp(0.0, 1.0) as f32, (1.0 - y) as f32))
        .to_vec(),
    });
    plot.traces.push(Trace {
        label: "Filter Env".into(),
        color: 1,
        points: [
            (0.0, 0.0),
            (fa, 1.0),
            (fa + fd, fsus),
            (note_off_t, fsus),
            ((note_off_t + fr).min(end), 0.0),
        ]
        .map(|(t, y)| ((t / end).clamp(0.0, 1.0) as f32, (1.0 - y) as f32))
        .to_vec(),
    });
    plot
}
