use oxitone_core::wire::RenderPosition;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InspectAudioOptions {
    pub path: PathBuf,
    pub asset_base_dir: Option<PathBuf>,
    pub start: Option<RenderPosition>,
    pub end: Option<RenderPosition>,
    #[serde(default)]
    pub tail_seconds: f64,
    #[serde(default)]
    pub selection: Selection,
    pub taps: Option<Vec<AudioTap>>,
    #[serde(default)]
    pub include_audio: bool,
}

#[derive(Clone, Default, Debug, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Selection {
    #[default]
    Mix,
    Audition {
        track_ids: Vec<String>,
    },
    CompareWithout {
        track_ids: Vec<String>,
    },
    CompareBypass {
        instance_id: String,
    },
    Probe {
        channel_id: String,
        notes: Option<Vec<ProbeNote>>,
    },
}

impl Selection {
    pub(super) fn caption(&self) -> Option<&'static str> {
        match self {
            Self::Mix => None,
            Self::Audition { .. } => Some("Track audition"),
            Self::CompareWithout { .. } => Some("A/B · track removal"),
            Self::CompareBypass { .. } => Some("A/B · insert bypass"),
            Self::Probe { .. } => Some("Controlled instrument probe"),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProbeNote {
    pub pitch: u8,
    pub velocity: f64,
}

#[derive(Clone, Debug, PartialEq, Eq, Ord, PartialOrd, Deserialize, Serialize)]
#[serde(
    tag = "stage",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum AudioTap {
    Master,
    Instrument {
        channel_id: String,
        #[serde(default)]
        port: usize,
    },
    Clip {
        clip_id: String,
    },
    PostInserts {
        channel_id: String,
    },
    PostFader {
        channel_id: String,
    },
    Bus {
        bus_id: String,
    },
    MasterSend {
        bus_id: String,
    },
}
