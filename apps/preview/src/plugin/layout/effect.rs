//! Purpose-built groupings for every bundled effect; descriptors own ranges and defaults.

use crate::plugin::layout::model::{Group, Page};
use oxitone_graph::PluginDescriptor;

pub fn pages(descriptor: &PluginDescriptor) -> Option<Vec<Page>> {
    if descriptor.plugin_version != "1.0.0" {
        return None;
    }
    let groups: &[(&str, &[&str])] = match descriptor.plugin_id.as_str() {
        "oxitone.eq" => &[
            ("Low shelf", &["band1.freqHz", "band1.gainDb"]),
            ("Low mid", &["band2.freqHz", "band2.q", "band2.gainDb"]),
            ("High mid", &["band3.freqHz", "band3.q", "band3.gainDb"]),
            ("High shelf", &["band4.freqHz", "band4.gainDb"]),
        ],
        "oxitone.filter" => &[("Filter", &["mode", "slope", "cutoffHz", "resonance"])],
        "oxitone.nonlinear-filter" => &[
            ("Filter", &["mode", "cutoffHz", "resonance"]),
            ("Drive", &["driveDb", "outputDb"]),
        ],
        "oxitone.compressor" => &[
            (
                "Compression",
                &["thresholdDb", "ratio", "kneeDb", "makeupDb"],
            ),
            (
                "Detector",
                &["detector", "attackMs", "releaseMs", "sidechainHighpassHz"],
            ),
            (
                "Periodic LFO",
                &[
                    "lfoShape",
                    "rateBeats",
                    "rateSeconds",
                    "lfoDepth",
                    "lfoPhase",
                ],
            ),
        ],
        "oxitone.gate" => &[
            ("Gate", &["thresholdDb", "hysteresisDb", "rangeDb", "flip"]),
            ("Envelope", &["attackMs", "holdMs", "releaseMs"]),
            ("Detector", &["sidechainHpHz", "sidechainLpHz", "listen"]),
        ],
        "oxitone.limiter" => &[
            ("Peak control", &["inputDb", "ceilingDb", "releaseMs"]),
            ("Sidechain", &["sidechainGainDb", "sidechainHighpassHz"]),
            (
                "Periodic LFO",
                &[
                    "lfoShape",
                    "rateBeats",
                    "rateSeconds",
                    "lfoDepth",
                    "lfoPhase",
                ],
            ),
        ],
        "oxitone.clipper" => &[("Clipping", &["mode", "driveDb", "outputDb"])],
        "oxitone.saturator" => &[(
            "Saturation",
            &["driveDb", "curve", "oversample", "outputDb"],
        )],
        "oxitone.distortion" => &[
            ("Shaping", &["mode", "driveDb", "bias"]),
            ("Output", &["toneHz", "outputDb"]),
        ],
        "oxitone.multiband" => &[
            ("Dynamics", &["depth", "upwardDb", "downwardRatio"]),
            (
                "Detector",
                &[
                    "lowerThresholdDb",
                    "upperThresholdDb",
                    "attackMs",
                    "releaseMs",
                ],
            ),
            ("Crossovers", &["lowHz", "highHz"]),
            (
                "Band levels",
                &["lowGainDb", "midGainDb", "highGainDb", "outputDb"],
            ),
        ],
        "oxitone.multiband-dynamics" => &[
            ("Dynamics", &["depth", "upwardDb", "downwardRatio", "time"]),
            ("Crossovers", &["lowHz", "highHz"]),
            (
                "Band levels",
                &["lowGainDb", "midGainDb", "highGainDb", "outputDb"],
            ),
        ],
        "oxitone.compactor" => &[
            ("Density", &["thresholdDb", "upwardDb", "transient"]),
            ("Timing & output", &["attackMs", "releaseMs", "outputDb"]),
        ],
        "oxitone.delay" => &[
            (
                "Time",
                &["timeBeats", "timeSeconds", "pingPong", "stereoOffset"],
            ),
            (
                "Feedback",
                &["feedback", "feedbackFilterHz", "highpassHz", "saturation"],
            ),
            ("Modulation & duck", &["modRateHz", "modDepth", "ducking"]),
        ],
        "oxitone.reverb" => &[
            ("Space", &["decaySeconds", "predelayMs", "damping"]),
            (
                "Wet signal",
                &["highpassHz", "lowpassHz", "width", "ducking"],
            ),
        ],
        "oxitone.convolver" => &[
            ("Space", &["predelayMs", "outputDb"]),
            ("Bandwidth", &["highpassHz", "lowpassHz"]),
        ],
        "oxitone.resonator" => &[
            ("Modes", &["frequencyHz", "inharmonicity", "decaySeconds"]),
            ("Color", &["brightness", "spread", "outputDb"]),
        ],
        "oxitone.chorus" => &[
            ("Modulation", &["voices", "rateHz", "depth", "delayMs"]),
            ("Feedback & stereo", &["feedback", "width"]),
            ("Wet filter", &["highpassHz", "lowpassHz"]),
        ],
        "oxitone.flanger" => &[
            ("Sweep", &["rateHz", "depthMs", "delayMs"]),
            ("Feedback & stereo", &["feedback", "stereo"]),
        ],
        "oxitone.phaser" => &[
            ("Sweep", &["rateHz", "depth", "centerHz"]),
            ("Notches", &["stages", "feedback"]),
        ],
        "oxitone.frequency-shifter" => &[("Translation", &["shiftHz", "stereoHz", "outputDb"])],
        "oxitone.pitch-shifter" => &[(
            "Transpose",
            &[
                "mode",
                "semitones",
                "cents",
                "sourceHz",
                "targetHz",
                "shiftHz",
                "outputDb",
            ],
        )],
        "oxitone.bitcrush" => &[
            ("Quantizer", &["mode", "bits", "rateHz", "jitter"]),
            ("Drive & filter", &["driveDb", "lowpassHz", "outputDb"]),
        ],
        "oxitone.spreader" => &[("Stereo", &["width", "amount", "bassMonoHz"])],
        "oxitone.utility" => &[("Signal", &["gainDb", "width", "mono", "polarity"])],
        "oxitone.transient-shaper" => &[
            ("Shaping", &["attackDb", "sustainDb", "clip"]),
            (
                "Timing",
                &["attackMs", "releaseMs", "detectorHz", "outputDb"],
            ),
        ],
        "oxitone.maximizer" => &[
            ("Loudness", &["thresholdDb", "ceilingDb", "character"]),
            ("Release & stereo", &["releaseMs", "stereoLink"]),
        ],
        "oxitone.balance" => &[
            ("Placement", &["balance", "pan", "width", "gainDb"]),
            (
                "Routing & polarity",
                &["channelMode", "invertLeft", "invertRight"],
            ),
            ("Phase", &["phaseAmount", "phaseHz"]),
        ],
        "oxitone.de-esser" => &[
            ("Detector", &["mode", "frequencyHz", "q", "listen"]),
            ("Dynamics", &["thresholdDb", "maxReductionDb", "releaseMs"]),
        ],
        "oxitone.auto-pan" => &[
            (
                "Modulation",
                &["shape", "rateBeats", "rateSeconds", "depth"],
            ),
            (
                "Stereo & bass",
                &["stereoPhase", "bassBypassHz", "outputDb"],
            ),
        ],
        id => super::mastering::groups(id)?,
    };
    Some(vec![Page {
        id: "main".into(),
        title: "Controls".into(),
        groups: groups
            .iter()
            .enumerate()
            .map(|(index, (title, ids))| {
                let controls: Vec<_> = ids
                    .iter()
                    .map(|id| crate::plugin::controls::builtin::control(descriptor, id))
                    .collect();
                Group {
                    id: format!("group-{index}"),
                    title: (*title).into(),
                    columns: controls
                        .iter()
                        .filter(|c| {
                            !matches!(c, crate::plugin::layout::model::Control::Choice { .. })
                        })
                        .count()
                        .clamp(1, 4) as u32,
                    controls,
                }
            })
            .collect(),
    }])
}
