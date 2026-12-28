//! Structural patch controls and pre-filter routing.
use super::{instance::arpeggiator::Pattern, modulation::matrix::MACROS};
use oxitone_dsp::gain_pan::stereo_width;
use oxitone_graph::abi::InsertLink;
use serde::Deserialize;

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Performance {
    pub arp: Option<Pattern>,
    pub buses: Option<[Bus; 2]>,
    pub key_ratio: Option<f64>,
    #[serde(default)]
    pub wide_unison: bool,
    pub bend_range: Option<f64>,
    pub stereo: Option<Stereo>,
    insert_macros: Option<Vec<Link>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Link {
    #[serde(rename = "macro")]
    control: usize,
    slot: usize,
    parameter: String,
    from: f64,
    to: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bus {
    sends: [f64; 4],
    gain: Option<f64>,
    drive: Option<f64>,
    width: Option<f64>,
    pan: Option<f64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stereo {
    left: Vec<f32>,
    right: Vec<f32>,
}

impl Performance {
    pub fn valid(&self) -> bool {
        self.arp.as_ref().is_none_or(Pattern::valid)
            && self
                .key_ratio
                .is_none_or(|r| (1. / 128.0..=16.).contains(&r))
            && self.bend_range.is_none_or(|r| (0.0..=96.).contains(&r))
            && self.buses.as_ref().is_none_or(|b| b.iter().all(Bus::valid))
            && self.stereo.as_ref().is_none_or(|s| {
                [&s.left, &s.right].iter().all(|v| {
                    (2..=32).contains(&v.len()) && v.iter().all(|p| (0.0..=1.).contains(p))
                })
            })
            && self.insert_macros.as_ref().is_none_or(|links| {
                (1..=16).contains(&links.len())
                    && links.iter().enumerate().all(|(i, l)| {
                        (1..=4).contains(&l.control)
                            && l.slot < 64
                            && (1..=128).contains(&l.parameter.len())
                            && !links[..i]
                                .iter()
                                .any(|p| p.slot == l.slot && p.parameter == l.parameter)
                    })
            })
    }
    pub fn links(&self, v: &[f64]) -> Vec<InsertLink> {
        self.insert_macros
            .iter()
            .flatten()
            .map(|l| InsertLink {
                source: format!("macro{}", l.control),
                initial: v[MACROS + l.control - 1],
                slot: l.slot,
                parameter: l.parameter.clone(),
                from: l.from,
                to: l.to,
            })
            .collect()
    }
}

impl Bus {
    fn valid(&self) -> bool {
        self.sends.iter().all(|s| (0.0..=1.).contains(s))
            && (0.0..=2.).contains(&self.gain.unwrap_or(1.))
            && (0.0..=1.).contains(&self.drive.unwrap_or(0.))
            && (0.0..=2.).contains(&self.width.unwrap_or(1.))
            && (-1.0..=1.).contains(&self.pan.unwrap_or(0.))
    }

    #[inline]
    pub fn process(&self, sources: [[f32; 2]; 4]) -> [f32; 2] {
        let mut x = [0.; 2];
        for (send, s) in self.sends.iter().zip(sources) {
            x[0] += send * f64::from(s[0]);
            x[1] += send * f64::from(s[1]);
        }
        let [l, r] = stereo_width(x[0], x[1], self.width.unwrap_or(1.));
        let drive = self.drive.unwrap_or(0.);
        let shape = |s: f64| {
            if drive == 0. {
                s
            } else {
                s * (1. - drive) + drive * (s * (1. + drive * 7.)).tanh()
            }
        };
        let gain = self.gain.unwrap_or(1.);
        let pan = self.pan.unwrap_or(0.);
        [
            (shape(l) * gain * (1. - pan.max(0.))) as f32,
            (shape(r) * gain * (1. + pan.min(0.))) as f32,
        ]
    }
}

impl Stereo {
    pub fn gains(&self, lfo: f32) -> [f32; 2] {
        [&self.left, &self.right].map(|v| {
            let x = (lfo * 0.5 + 0.5).clamp(0., 1.) * (v.len() - 1) as f32;
            let i = (x as usize).min(v.len() - 2);
            v[i] + (v[i + 1] - v[i]) * (x - i as f32)
        })
    }
}
