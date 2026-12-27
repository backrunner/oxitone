//! Suno 12-stem and 16-stem (+Drum Kit) instrument taxonomy, band layout, and Mega-53 head maps.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemMode {
    TwoStem,
    FourStem,
    TwelveStem,
    SixteenStem,
}

impl StemMode {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "2-stem" => Some(Self::TwoStem),
            "4-stem" => Some(Self::FourStem),
            "12-stem" => Some(Self::TwelveStem),
            "16-stem" => Some(Self::SixteenStem),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::TwoStem => "2-stem",
            Self::FourStem => "4-stem",
            Self::TwelveStem => "12-stem",
            Self::SixteenStem => "16-stem",
        }
    }
}

pub const DEFAULT_BANDS: [usize; 62] = [
    2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 4, 4, 4, 4, 4, 4, 4, 4,
    4, 4, 4, 4, 12, 12, 12, 12, 12, 12, 12, 12, 24, 24, 24, 24, 24, 24, 24, 24, 48, 48, 48, 48, 48,
    48, 48, 48, 128, 129,
];

pub const ANCHOR_4_INSTRUMENTS: &[&str] = &["drums", "bass", "other", "vocals"];

pub const MEGA_53_INSTRUMENTS: &[&str] = &[
    "accordion",
    "acoustic-guitar",
    "back-vocal",
    "banjo",
    "bass",
    "bassoon",
    "bells",
    "bowed_strings",
    "brass",
    "cello",
    "clarinet",
    "congas",
    "digital-piano",
    "dobro",
    "double-bass",
    "drums",
    "electric-guitar",
    "flute",
    "french-horn",
    "glockenspiel",
    "guitar",
    "harmonica",
    "harp",
    "harpsichord",
    "hh",
    "keys",
    "kick",
    "lead-vocal",
    "mandolin",
    "marimba",
    "oboe",
    "organ",
    "percussion",
    "piano",
    "saxophone",
    "sitar",
    "snare",
    "strings",
    "synth",
    "tambourine",
    "timpani",
    "toms",
    "triangle",
    "trombone",
    "trumpet",
    "tuba",
    "ukulele",
    "viola",
    "violin",
    "vocal",
    "wind",
    "wind-chimes",
    "woodwind",
];

pub const VOCAL_GROUPS: &[(&str, &[&str])] = &[
    ("Lead Vocals", &["lead-vocal"]),
    ("Backing Vocals", &["back-vocal"]),
];

pub const DRUM_KIT_GROUPS: &[(&str, &[&str])] = &[
    ("Kick", &["kick"]),
    ("Snare", &["snare"]),
    ("Hi-Hat", &["hh"]),
    ("Toms", &["toms"]),
];

pub const OTHER_MELODIC_GROUPS: &[(&str, &[&str])] = &[
    (
        "Percussion",
        &["percussion", "congas", "tambourine", "timpani"],
    ),
    ("Guitar", &["guitar", "acoustic-guitar", "electric-guitar"]),
    ("Keyboards", &["keys", "piano", "digital-piano", "organ"]),
    ("Strings", &["strings", "bowed_strings", "violin", "cello"]),
    ("Synth", &["synth"]),
    ("Brass", &["brass", "trumpet", "trombone"]),
    ("Woodwinds", &["woodwind", "flute", "saxophone", "clarinet"]),
];

pub const SUNO_12_ORDER: &[&str] = &[
    "Lead Vocals",
    "Backing Vocals",
    "Drums",
    "Percussion",
    "Bass",
    "Guitar",
    "Keyboards",
    "Strings",
    "Synth",
    "Brass",
    "Woodwinds",
    "FX / Other",
];

pub const SUNO_16_ORDER: &[&str] = &[
    "Lead Vocals",
    "Backing Vocals",
    "Kick",
    "Snare",
    "Hi-Hat",
    "Toms",
    "Cymbals",
    "Percussion",
    "Bass",
    "Guitar",
    "Keyboards",
    "Strings",
    "Synth",
    "Brass",
    "Woodwinds",
    "FX / Other",
];

/// Ordered deduplicated list of the 29 Mega-53 heads needed across all 12-stem & 16-stem modes.
pub fn active_mega_instruments() -> Vec<&'static str> {
    let mut seen = Vec::with_capacity(29);
    for group_list in [VOCAL_GROUPS, DRUM_KIT_GROUPS, OTHER_MELODIC_GROUPS] {
        for &(_display, members) in group_list {
            for &inst in members {
                if !seen.contains(&inst) {
                    seen.push(inst);
                }
            }
        }
    }
    seen
}

/// Compact model-head indices in inference order, plus the mapping from
/// folded group outputs to names in the requested arrangement.
pub(super) struct GroupPlan {
    pub active: Vec<usize>,
    pub folds: Vec<Vec<usize>>,
    pub names: Vec<&'static str>,
}

impl GroupPlan {
    pub fn new(instruments: &[&str], mode: StemMode) -> crate::metal::StemResult<Self> {
        let mut plan = Self {
            active: Vec::new(),
            folds: Vec::new(),
            names: Vec::new(),
        };
        let kit = if mode == StemMode::SixteenStem {
            DRUM_KIT_GROUPS
        } else {
            &[]
        };
        for &(name, members) in VOCAL_GROUPS.iter().chain(kit).chain(OTHER_MELODIC_GROUPS) {
            let mut fold = Vec::with_capacity(members.len());
            for member in members {
                let head = instruments
                    .iter()
                    .position(|m| m == member)
                    .ok_or_else(|| {
                        crate::metal::StemError::Audio(format!("missing model head {member}"))
                    })?;
                let index = plan
                    .active
                    .iter()
                    .position(|&h| h == head)
                    .unwrap_or_else(|| {
                        plan.active.push(head);
                        plan.active.len() - 1
                    });
                fold.push(index);
            }
            plan.names.push(name);
            plan.folds.push(fold);
        }
        Ok(plan)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/taxonomy.rs"]
mod tests;
