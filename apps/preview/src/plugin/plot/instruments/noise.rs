//! Spectral tilt + filter magnitude response and envelope plot for `oxitone.noise@1.0.0`.
use oxitone_dsp::biquad::{design, resonance_q, BiquadKind};

use crate::plugin::controls::parameter_drag::Range;
use crate::plugin::plot::dispatch::{Input, Plot, Trace};
use crate::plugin::plot::graph::handle::{Axis, Handle};
use crate::plugin::plot::response_view::response_db;

pub fn build(p: &Input<'_>) -> Vec<Plot> {
    let motion = if p.v("sweep.enabled") > 0. {
        sweep_plot(p)
    } else {
        envelope_plot(p)
    };
    vec![spectrum_plot(p), motion]
}

fn sweep_plot(p: &Input<'_>) -> Plot {
    let start = p.v("filter.cutoff");
    let target = p.v("sweep.toHz");
    let sweep =
        oxitone_instruments::noise::Sweep::new(target, p.v("sweep.curve"), p.v("sweep.fade"));
    let bypass = p.v("filter.type") == 3.;
    let max = (p.sample_rate * 0.45).min(20_000.);
    let detail = if bypass {
        "Filter off".into()
    } else {
        format!("{:.0} → {:.0} Hz", start.min(max), target.min(max))
    };
    let mut plot = Plot::new("Beat sweep", detail);
    plot.x = vec![
        (0., "0".into()),
        (1., format!("{} beats", p.v("sweep.beats"))),
    ];
    plot.y = vec![(0., "100%".into()), (0.5, "50%".into()), (1., "0%".into())];
    if !bypass {
        plot.curve("Cutoff (log)", 0, |x| {
            1. - (sweep.cutoff(start, x).min(max) / 20.).ln() / (max / 20.).ln()
        });
    }
    plot.curve("Gain", 1, |x| 1. - sweep.gain(x));
    plot
}

fn db_to_y(db: f64) -> f64 {
    ((24.0 - db) / 60.0).clamp(0.0, 1.0)
}

fn spectrum_plot(p: &Input<'_>) -> Plot {
    let color = (p.v("color").round() as usize).min(5);
    let color_names = ["White", "Pink", "Brown", "Blue", "Violet", "Crackle"];
    let cutoff = p
        .v("filter.cutoff")
        .clamp(20.0, (p.sample_rate * 0.45).max(20.0));
    let mode = p.v("filter.type").round() as usize;
    let kind = [
        BiquadKind::Lowpass,
        BiquadKind::Highpass,
        BiquadKind::Bandpass,
    ]
    .get(mode)
    .copied();
    let q = resonance_q(p.v("filter.resonance"));
    let rate = p.sample_rate.max(8000.);
    let coeffs = kind.map(|k| design(k, rate, cutoff, q, 0.));
    let low_cut = p.v("filter.lowCutHz");
    let highpass = (low_cut > 0.).then(|| {
        design(
            BiquadKind::Highpass,
            rate,
            low_cut,
            std::f64::consts::FRAC_1_SQRT_2,
            0.,
        )
    });
    let main = kind.map_or_else(|| "Filter off".into(), |_| format!("{cutoff:.0} Hz"));

    let mut plot = Plot::new(
        "Noise spectrum & filter",
        format!("{} · {main}", color_names[color]),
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
    let filtered = |x| {
        let hz = p.hz(x);
        let total = oxitone_instruments::noise::color_tilt_db(color, hz)
            + coeffs.map_or(0., |c| response_db(c, hz, rate))
            + highpass.map_or(0., |c| response_db(c, hz, rate));
        db_to_y(total)
    };
    plot.curve("Filtered output", 0, filtered);
    // Put the edit point on the actual colored response, including the separate low cut.
    if kind.is_some() {
        let axis = Range::frequency(p.hz_max());
        let x = axis.fraction(cutoff);
        let resonance = p
            .details
            .parameters
            .iter()
            .find(|v| v.spec.id == "filter.resonance")
            .unwrap();
        plot.handles.push(Handle {
            label: "F".into(),
            position: (x as f32, filtered(x) as f32),
            color: 0,
            x: Some(Axis::new("filter.cutoff", axis)),
            y: Some(Axis::new(
                "filter.resonance",
                Range::parameter(&resonance.spec),
            )),
            auxiliary: None,
        });
    }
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
