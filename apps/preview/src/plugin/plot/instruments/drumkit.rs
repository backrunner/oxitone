//! Source-derived pad map and tone/role-mix visual for `oxitone.drumkit@1.0.0`.
use oxitone_dsp::biquad::{design, BiquadKind};

use crate::piano::layout::note_name;
use crate::plugin::plot::dispatch::{Input, Plot, Region};
use crate::plugin::plot::response_view::response_db;

pub fn build(p: &Input<'_>) -> Vec<Plot> {
    let mut pads = pad_map_plot(p);
    pads.diagram = crate::plugin::plot::dispatch::Diagram::Pads;
    vec![pads, tone_mix_plot(p)]
}

fn role_color(role: &str) -> usize {
    match role {
        "kick" => 0,
        "snare" => 1,
        "hat" => 2,
        "tom" => 3,
        "cymbal" => 4,
        _ => 5,
    }
}

fn pad_map_plot(p: &Input<'_>) -> Plot {
    let regions = p
        .details
        .state
        .as_ref()
        .and_then(|s| s.get("regions"))
        .and_then(|s| s.as_array());

    let mode = if p.v("playMode").round() as usize == 1 {
        "Gate"
    } else {
        "One-shot"
    };

    let Some(list) = regions.filter(|r| !r.is_empty()) else {
        let mut plot = Plot::new("Drum pad map", format!("{mode} · no pads mapped"));
        plot.y = vec![(0.0, "127".into()), (0.5, "64".into()), (1.0, "1".into())];
        let names = ["Kick", "Snare", "Hat", "Tom", "Cym", "Perc"];
        for (i, name) in names.iter().enumerate() {
            plot.x.push((i as f32 / 6.0, (*name).into()));
            plot.regions.push(Region {
                label: (*name).into(),
                color: i,
                rect: [i as f32 / 6.0, 0.3, 1.0 / 6.0, 0.4],
            });
        }
        return plot;
    };

    let mut min_k = 127.0f64;
    let mut max_k = 0.0f64;
    for r in list {
        let lo = r["keyRange"][0].as_f64().unwrap_or(36.0).clamp(0.0, 127.0);
        let hi = r["keyRange"][1].as_f64().unwrap_or(lo).clamp(lo, 127.0);
        min_k = min_k.min(lo);
        max_k = max_k.max(hi);
    }
    let span = (max_k - min_k + 1.0).max(1.0);
    let mut plot = Plot::new("Drum pad map", format!("{} regions · {mode}", list.len()));
    let lo_u8 = min_k.round() as u8;
    let hi_u8 = max_k.round() as u8;
    let mid_u8 = ((min_k + max_k) * 0.5).round() as u8;
    for note in [lo_u8, mid_u8, hi_u8] {
        let x = (f64::from(note - lo_u8) + 0.5) / span;
        if !plot.x.iter().any(|(at, _)| *at == x as f32) {
            plot.x.push((x as f32, note_name(note)));
        }
    }
    plot.y = vec![(0.0, "127".into()), (0.5, "64".into()), (1.0, "1".into())];

    for r in list {
        let lo = r["keyRange"][0].as_f64().unwrap_or(36.0).clamp(0.0, 127.0);
        let hi = r["keyRange"][1].as_f64().unwrap_or(lo).clamp(lo, 127.0);
        let soft = r["velocityRange"][0]
            .as_f64()
            .unwrap_or(1.0)
            .clamp(1.0, 127.0);
        let loud = r["velocityRange"][1]
            .as_f64()
            .unwrap_or(127.0)
            .clamp(soft, 127.0);
        let role = r["role"].as_str().unwrap_or("perc");
        let root = r["rootKey"].as_f64().unwrap_or(lo).clamp(0.0, 127.0) as u8;
        plot.regions.push(Region {
            label: format!(
                "{} {}",
                match role {
                    "kick" => "Kick",
                    "snare" => "Snare",
                    "hat" => "Hat",
                    "tom" => "Tom",
                    "cymbal" => "Cymbal",
                    _ => "Perc",
                },
                note_name(root)
            ),
            color: role_color(role),
            rect: [
                ((lo - min_k) / span).clamp(0.0, 1.0) as f32,
                (1.0 - loud / 127.0).clamp(0.0, 1.0) as f32,
                ((hi - lo + 1.0) / span).clamp(0.0, 1.0) as f32,
                ((loud - soft + 1.0) / 127.0).clamp(0.0, 1.0) as f32,
            ],
        });
    }
    plot.keyboard = Some(Box::new(
        crate::plugin::sample_map::Keyboard::new(lo_u8, hi_u8).bind(p.details, &plot.regions),
    ));
    plot
}

fn tone_mix_plot(p: &Input<'_>) -> Plot {
    let tone = p.v("tone").clamp(-1.0, 1.0);
    let decay = p.v("decay").clamp(0.05, 1.0);
    let gain_db = tone * 6.0;
    let sr = p.sample_rate.max(8000.0);
    let lo = design(
        BiquadKind::LowShelf,
        sr,
        1000.0,
        std::f64::consts::FRAC_1_SQRT_2,
        -gain_db,
    );
    let hi = design(
        BiquadKind::HighShelf,
        sr,
        1000.0,
        std::f64::consts::FRAC_1_SQRT_2,
        gain_db,
    );

    let mut plot = Plot::new(
        "Kit tone",
        format!("Tilt {gain_db:+.1} dB · Decay {:.0}%", decay * 100.0),
    );
    p.frequency_axis(&mut plot);
    plot.y = vec![
        (0.0, "+6 dB".into()),
        (0.5, "0 dB".into()),
        (1.0, "-6 dB".into()),
    ];
    plot.baseline = 0.5;
    plot.curve("Tone tilt", 0, |x| {
        let hz = p.hz(x);
        let db = response_db(lo, hz, sr) + response_db(hi, hz, sr);
        ((6.0 - db) / 12.0).clamp(0.0, 1.0)
    });

    use crate::plugin::{
        controls::parameter_drag::Range,
        plot::graph::handle::{Axis, Handle},
    };
    plot.handles.push(Handle {
        label: "T".into(),
        color: 0,
        position: (1., (0.5 - 0.5 * tone) as f32),
        x: None,
        y: Some(Axis::new("tone", Range::linear(-1., 1.))),
        auxiliary: None,
    });
    plot.diagram = crate::plugin::plot::dispatch::Diagram::KitTone;
    plot
}
