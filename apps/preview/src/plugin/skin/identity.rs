//! One product identity per bundled device: colors, faceplate, knob caps and a plain tagline.
use super::cap::Cap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Finish {
    /// Tinted synth panel.
    Aurora,
    /// Neutral powder coat.
    Graphite,
    /// Cool rack steel.
    Steel,
    /// Warm satin finish.
    Bronze,
    /// Dark slate finish.
    Slate,
    /// Smooth coated glass for analysis and correction.
    Glass,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Identity {
    pub tagline: &'static str,
    pub mark: super::mark::Mark,
    /// Light source of the primary trace, dials and lamps on a dark display.
    pub accent: u32,
    pub second: u32,
    pub finish: Finish,
    pub cap: Cap,
}

pub(crate) fn identity(plugin_id: &str) -> Option<Identity> {
    use {Cap::*, Finish::*};
    let id = plugin_id.strip_prefix("oxitone.")?;
    let (tagline, accent, second, finish, cap) = match id {
        "wavetable" => (
            "Three-oscillator morphing synth",
            0x45e6c5,
            0x7d9bff,
            Aurora,
            Halo,
        ),
        "additive" => ("Harmonic synthesizer", 0xffc24d, 0xff6f9f, Aurora, Halo),
        "noise" => (
            "Noise and sweep generator",
            0x6fd8ff,
            0xb18cff,
            Aurora,
            Halo,
        ),
        "sampler" => (
            "Single-sample instrument",
            0x78a9ff,
            0x5ee6cf,
            Graphite,
            Spun,
        ),
        "multisampler" => (
            "Key and velocity mapped sampler",
            0x9aa2ff,
            0xff9ccb,
            Graphite,
            Spun,
        ),
        "drumkit" => ("Drum sampler", 0xff6d5a, 0xffb84a, Slate, Rubber),
        "slicer" => ("Loop slicer", 0x4fc9ff, 0xffd05c, Graphite, Rubber),

        "eq" => ("Four-band equalizer", 0xa6ec62, 0x59c5ff, Glass, Halo),
        "dynamic-eq" => (
            "Equalizer that moves with level",
            0x62ecb0,
            0xffc659,
            Glass,
            Halo,
        ),
        "filter" => ("Multimode filter", 0xffab4a, 0x6fd0ff, Bronze, Bakelite),
        "nonlinear-filter" => ("Driven resonant filter", 0xd4f53c, 0xff7a4a, Steel, Rubber),
        "isolator" => ("Three-band isolator", 0xff5f6d, 0x5ab8ff, Steel, Rubber),
        "bass-contour" => ("Low-end shaper", 0xff9d57, 0x7fd6ff, Graphite, Console),
        "spectral-balancer" => ("Adaptive tonal balance", 0x7fe7d6, 0xc59bff, Glass, Halo),

        "compressor" => ("Peak and RMS compressor", 0x5fc9ff, 0xffb45c, Steel, Spun),
        "bus-compressor" => (
            "Glue for groups and mixes",
            0xffbe55,
            0xff7468,
            Steel,
            Console,
        ),
        "gate" => ("Gate and ducker", 0x7bee9c, 0xffc65a, Steel, Spun),
        "limiter" => ("Peak limiter", 0xff6459, 0xffc457, Steel, Console),
        "maximizer" => ("Loudness maximizer", 0xffcf4a, 0xff7d5e, Steel, Bakelite),
        "compactor" => (
            "Upward and downward compression",
            0xff8fb1,
            0x7fc7ff,
            Graphite,
            Console,
        ),
        "multiband" => (
            "Three-band upward and downward compression",
            0xff6fae,
            0x79a8ff,
            Graphite,
            Halo,
        ),
        "multiband-dynamics" => ("Three-band compressor", 0xff8d78, 0x74c5ff, Graphite, Spun),
        "multiband-transient" => (
            "Attack and sustain by band",
            0xffa05c,
            0x7ce0d0,
            Graphite,
            Spun,
        ),
        "de-esser" => ("Sibilance control", 0x8fd3ff, 0xffa0b8, Glass, Halo),
        "transient-shaper" => (
            "Attack and sustain control",
            0xffb14f,
            0x72d3ff,
            Steel,
            Rubber,
        ),

        "distortion" => ("Four-mode distortion", 0xff5b36, 0xffc04a, Slate, Bakelite),
        "clipper" => ("Hard and soft clipper", 0xff7f3a, 0xffd36a, Slate, Rubber),
        "saturator" => ("Smooth saturation", 0xffa24f, 0xff6e54, Bronze, Pearl),
        "bitcrush" => (
            "Bit depth and sample rate reducer",
            0x7dff72,
            0x59d7ff,
            Slate,
            Rubber,
        ),
        "exciter" => (
            "Three-band harmonic exciter",
            0xffdf5c,
            0xff8e5a,
            Graphite,
            Halo,
        ),
        "warmth" => (
            "Valve and transformer color",
            0xffa03f,
            0xff5f45,
            Bronze,
            Bakelite,
        ),
        "bass-enhancer" => (
            "Low harmonics generator",
            0xff8a47,
            0xb88cff,
            Slate,
            Console,
        ),
        "tape" => ("Two-track tape machine", 0xffab55, 0x86dcd4, Steel, Spun),

        "delay" => ("Tempo delay", 0x4fdcec, 0xff8ccf, Aurora, Halo),
        "reverb" => ("Algorithmic reverb", 0xa48dff, 0x5fd3ff, Aurora, Halo),
        "convolver" => ("Impulse response reverb", 0xc79dff, 0x7be0d2, Aurora, Halo),
        "resonator" => ("Tuned resonant modes", 0xff94df, 0x8fb0ff, Aurora, Halo),
        "chorus" => ("Dual and ensemble chorus", 0x8f8bff, 0x5fe3f0, Aurora, Halo),
        "flanger" => ("Stereo flanger", 0x5cf0c4, 0x7f9dff, Aurora, Halo),
        "phaser" => ("Allpass phaser", 0xff8a66, 0xb77dff, Aurora, Halo),
        "pitch-shifter" => (
            "Pitch and frequency shift",
            0xff80d5,
            0x7ec8ff,
            Aurora,
            Halo,
        ),
        "frequency-shifter" => (
            "Inharmonic frequency shifter",
            0x6ff2e0,
            0xff9b6b,
            Aurora,
            Halo,
        ),
        "auto-pan" => ("Tempo-locked panner", 0x7ab6ff, 0xffb86a, Aurora, Halo),

        "balance" => (
            "Pan, balance and routing",
            0x7fc1ff,
            0xffc26e,
            Graphite,
            Spun,
        ),
        "spreader" => ("Stereo widener", 0x74d4ff, 0xc08eff, Graphite, Halo),
        "stereo-imager" => ("Three-band stereo width", 0x6db4ff, 0x67ecc8, Glass, Halo),
        "utility" => (
            "Gain, width and polarity",
            0xb9c6d8,
            0x69d3bf,
            Graphite,
            Spun,
        ),

        "spectrum" => ("Spectrum analyzer", 0x58dcff, 0xffb95c, Glass, Halo),
        "oscilloscope" => ("Triggered oscilloscope", 0x6dff9e, 0xffd05e, Glass, Halo),
        "vectorscope" => ("Stereo phase scope", 0x6bf0c6, 0xff8fb0, Glass, Halo),
        "spectrogram" => ("Scrolling spectrogram", 0xff9d5a, 0xc07bff, Glass, Halo),
        "loudness" => ("LUFS and true peak meter", 0x8df07a, 0xffc65a, Glass, Halo),
        _ => return None,
    };
    Some(Identity {
        tagline,
        mark: super::mark::for_device(id)?,
        accent,
        second,
        finish,
        cap,
    })
}
