//! Readable units for front panels, drag overlays and Inspect. A vendor ID
//! such as "pan" cannot override the unit supplied by its own descriptor.
use super::details::ParameterDetail;
use crate::ui::parameter_format::number;
use oxitone_core::wire::{ParameterSpec, ParameterUnit};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Readout {
    Descriptor,
    Pan,
    Percent,
    SignedPercent,
    Phase,
    FrequencyOffset,
    Semitones,
    Cents,
    Milliseconds,
    Ratio,
    Scale,
    Quality,
    Loudness,
    SpectralTilt,
    RootKey,
}

impl Readout {
    pub fn builtin(spec: &ParameterSpec) -> Self {
        let id = spec.id.as_str();
        match id {
            "targetLufs" => Self::Loudness,
            "tiltDb" => Self::SpectralTilt,
            "rootKey" => Self::RootKey,
            "ratio" | "downwardRatio" => Self::Ratio,
            "time" => Self::Scale,
            "q" => Self::Quality,
            id if id.ends_with(".q") => Self::Quality,
            id if id.ends_with("Ms") => Self::Milliseconds,
            _ if spec.unit != ParameterUnit::Normalized => Self::Descriptor,
            "pan" | "balance" => Self::Pan,
            "shiftHz" | "stereoHz" => Self::FrequencyOffset,
            "semitones" => Self::Semitones,
            "cents" => Self::Cents,
            id if id.ends_with(".detune") => Self::Cents,
            "lfoPhase" => Self::Phase,
            id if id.ends_with(".phase") => Self::Phase,
            "level" | "width" | "lowWidth" | "midWidth" | "highWidth" | "crosstalk" => {
                Self::Percent
            }
            id if id.ends_with(".level") && spec.max == 2. => Self::Percent,
            "feedback" if spec.min == 0. => Self::Percent,
            "punch" | "bias" | "feedback" | "phaseAmount" | "stereoOffset" | "silk"
            | "transient" | "color" => Self::SignedPercent,
            "character" if spec.min < 0. => Self::SignedPercent,
            _ => Self::Descriptor,
        }
    }
}

impl ParameterDetail {
    pub fn display_value(&self) -> String {
        let v = self.value;
        match self.readout {
            Readout::Descriptor => declared(&self.spec, v),
            Readout::Pan if v.abs() < 0.005 => "Center".into(),
            Readout::Pan => format!("{} {:.0}%", if v < 0. { "L" } else { "R" }, v.abs() * 100.),
            Readout::Percent => percent(v),
            Readout::SignedPercent if v.abs() < 0.005 => "0%".into(),
            Readout::SignedPercent => format!("{:+.0}%", v * 100.),
            Readout::Phase => format!("{:.0}°", v * 360.),
            Readout::FrequencyOffset if v.abs() < 0.005 => "0 Hz".into(),
            Readout::FrequencyOffset if v.abs() < 10. => format!("{v:+.2} Hz"),
            Readout::FrequencyOffset if v.abs() < 100. => format!("{v:+.1} Hz"),
            Readout::FrequencyOffset => format!("{v:+.0} Hz"),
            Readout::Semitones => semitones(v),
            Readout::Cents => format!("{} ct", number((v * 10.).round() / 10.)),
            Readout::Milliseconds => milliseconds(v),
            Readout::Ratio => format!("{v:.1}:1"),
            Readout::Scale => format!("{v:.2}×"),
            Readout::Quality => format!("{v:.2}"),
            Readout::Loudness => format!("{v:.1} LUFS"),
            Readout::SpectralTilt => format!("{v:+.1} dB/oct"),
            Readout::RootKey => crate::piano::layout::note_name(v as u8),
        }
    }
}

fn milliseconds(v: f64) -> String {
    if v > 0. && v < 1. {
        format!("{v:.2} ms")
    } else {
        format!("{v:.1} ms")
    }
}

fn percent(v: f64) -> String {
    format!("{:.0}%", v * 100.)
}

fn semitones(v: f64) -> String {
    format!("{} st", number((v * 100.).round() / 100.))
}

fn beats(v: f64) -> String {
    // Fractions preserve the exact 1/32-beat minimum without eating a column.
    if v > 0. && v < 1. {
        for d in [2, 3, 4, 6, 8, 12, 16, 24, 32] {
            let n = v * d as f64;
            if n.round() > 0. && (n - n.round()).abs() < 1e-8 {
                return format!("{n:.0}/{d} beat");
            }
        }
    }
    if v == 1. {
        "1 beat".into()
    } else {
        format!("{} beats", number(v))
    }
}

fn declared(spec: &ParameterSpec, v: f64) -> String {
    match spec.unit {
        ParameterUnit::Beats => beats(v),
        ParameterUnit::Db => format!("{v:.1} dB"),
        ParameterUnit::Hz if v.abs() >= 1000. => format!("{:.2} kHz", v / 1000.),
        ParameterUnit::Hz if v.abs() < 10. => format!("{v:.2} Hz"),
        ParameterUnit::Hz if v.abs() < 100. => format!("{v:.1} Hz"),
        ParameterUnit::Hz => format!("{v:.0} Hz"),
        ParameterUnit::Seconds if v.abs() < 1. => milliseconds(v * 1000.),
        ParameterUnit::Seconds => format!("{v:.2} s"),
        ParameterUnit::Semitones => semitones(v),
        ParameterUnit::Normalized if spec.min == 0. && spec.max == 1. => percent(v),
        ParameterUnit::Normalized | ParameterUnit::Enum => number(v),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/plugin/readout.rs"]
mod tests;
