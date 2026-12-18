//! Bundled layout groups for mastering, dynamics, tape, warmth, and low-end processors.
pub fn groups(id: &str) -> Option<&'static [(&'static str, &'static [&'static str])]> {
    Some(match id {
        "oxitone.stereo-imager" => &[
            ("Crossovers", &["lowHz", "highHz"]),
            ("Band width", &["lowWidth", "midWidth", "highWidth"]),
            (
                "Stereoize & output",
                &["stereoize", "stereoizeMs", "outputDb"],
            ),
        ],
        "oxitone.dynamic-eq" => &[
            (
                "Low shelf",
                &[
                    "band1.freqHz",
                    "band1.q",
                    "band1.gainDb",
                    "band1.dynDb",
                    "band1.thresholdDb",
                ],
            ),
            (
                "Low mid",
                &[
                    "band2.freqHz",
                    "band2.q",
                    "band2.gainDb",
                    "band2.dynDb",
                    "band2.thresholdDb",
                ],
            ),
            (
                "High mid",
                &[
                    "band3.freqHz",
                    "band3.q",
                    "band3.gainDb",
                    "band3.dynDb",
                    "band3.thresholdDb",
                ],
            ),
            (
                "High shelf",
                &[
                    "band4.freqHz",
                    "band4.q",
                    "band4.gainDb",
                    "band4.dynDb",
                    "band4.thresholdDb",
                ],
            ),
            ("Timing & output", &["attackMs", "releaseMs", "outputDb"]),
        ],
        "oxitone.multiband-transient" => &[
            ("Crossovers", &["lowHz", "highHz"]),
            ("Low band", &["lowAttackDb", "lowSustainDb"]),
            ("Mid band", &["midAttackDb", "midSustainDb"]),
            ("High band", &["highAttackDb", "highSustainDb"]),
            (
                "Timing & output",
                &["attackMs", "releaseMs", "clip", "outputDb"],
            ),
        ],
        "oxitone.spectral-balancer" => &[
            (
                "Correction",
                &["profile", "mode", "amount", "crestDb", "speed"],
            ),
            (
                "Focus & output",
                &["focusLowHz", "focusHighHz", "delta", "outputDb"],
            ),
        ],
        "oxitone.bus-compressor" => &[
            ("Glue", &["thresholdDb", "ratio", "kneeDb", "makeupDb"]),
            (
                "Timing & detector",
                &["attackMs", "releaseMs", "autoRelease", "sidechainHpHz"],
            ),
            ("Stereo & blend", &["stereoLink", "parallelMix"]),
        ],
        "oxitone.warmth" => &[
            ("Harmonic stage", &["character", "driveDb", "amount"]),
            ("Tone & output", &["bodyHz", "bodyDb", "silk", "outputDb"]),
        ],
        "oxitone.bass-enhancer" => &[
            (
                "Harmonics",
                &["frequencyHz", "harmonics", "driveDb", "character"],
            ),
            (
                "Sub & protection",
                &["subAmount", "rumbleHz", "dryLow", "outputDb"],
            ),
        ],
        "oxitone.bass-contour" => &[
            (
                "Focus & dynamics",
                &["crossoverHz", "punch", "monoStrength", "listenLow"],
            ),
            (
                "Push-pull contour",
                &["contourHz", "boostDb", "cutDb", "outputDb"],
            ),
        ],
        "oxitone.exciter" => &[
            (
                "Crossovers & color",
                &["lowHz", "highHz", "color", "lowpassHz"],
            ),
            (
                "Low & mid",
                &["lowDriveDb", "lowAmount", "midDriveDb", "midAmount"],
            ),
            ("High & output", &["highDriveDb", "highAmount", "outputDb"]),
        ],
        "oxitone.tape" => &[
            (
                "Machine & saturation",
                &["speed", "driveDb", "bias", "hfComp"],
            ),
            ("Head bump & tone", &["headBumpHz", "headBumpDb", "toneHz"]),
            (
                "Motion & output",
                &["wow", "flutter", "crosstalk", "outputDb"],
            ),
        ],
        "oxitone.isolator" => &[
            ("Crossovers", &["lowHz", "highHz"]),
            ("Band gains", &["lowGainDb", "midGainDb", "highGainDb"]),
            ("Band kills", &["lowKill", "midKill", "highKill"]),
            ("Cuts & output", &["highpassHz", "lowpassHz", "outputDb"]),
        ],
        _ => return None,
    })
}
