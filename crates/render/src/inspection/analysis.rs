//! Serialize the portable report from the measurements used to draw the figures.
use super::spectrum::{self, Spectrum};
use serde::{ser::SerializeSeq, Serialize, Serializer};
use serde_json::{json, Value};
use std::{fs::File, io::BufReader, path::PathBuf};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Analysis<'a> {
    pub format: &'static str,
    pub project_name: Option<&'a str>,
    #[serde(flatten)]
    pub performance: &'a Value,
    pub catalog: &'a Value,
    pub column_edges_frames: Vec<String>,
    pub spectrum: &'a Value,
    pub track_activity: &'a [Value],
    pub events: EventLog,
    pub signals: Vec<SignalData<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SignalData<'a> {
    #[serde(flatten)]
    pub summary: &'a Value,
    #[serde(flatten)]
    pub levels: &'a Value,
    pub spectrogram_dbfs: Option<SpectrogramDbfs<'a>>,
}

/// The source log has already been flushed. Serialize one event at a time for long performances.
pub(super) struct EventLog(pub PathBuf);
impl Serialize for EventLog {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::Error;
        let file = File::open(&self.0).map_err(S::Error::custom)?;
        let events =
            serde_json::Deserializer::from_reader(BufReader::new(file)).into_iter::<Value>();
        let mut seq = serializer.serialize_seq(None)?;
        for event in events {
            seq.serialize_element(&event.map_err(S::Error::custom)?)?;
        }
        seq.end()
    }
}

pub(super) struct SpectrogramDbfs<'a>(pub &'a Spectrum);
impl Serialize for SpectrogramDbfs<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(self.0.grid.len()))?;
        for column in &self.0.grid {
            let dbfs = column
                .map(|power| (power > 0.).then(|| (100. * f64::from(power).log10()).round() / 10.));
            seq.serialize_element(dbfs.as_slice())?;
        }
        seq.end()
    }
}

pub(super) fn spectrum_axis(rate: u32) -> Value {
    let centers: Vec<_> = (0..spectrum::BANDS)
        .map(|i| spectrum::band_hz(i as f64, rate))
        .collect();
    json!({
        "windows": [spectrum::LOW_WINDOW, spectrum::HIGH_WINDOW],
        "crossoverHz": spectrum::CROSSOVER, "hopFrames": spectrum::HOP,
        "bands": spectrum::BANDS, "frequencyScale": "log", "rangeHz": [20., spectrum::max_hz(rate)],
        "displayDbfs": [spectrum::FLOOR, 0.], "bandPeakBoundariesHz": spectrum::BAND_PEAK_BOUNDARIES,
        "bandCentersHz": centers, "matrixAxes": ["timeColumn", "frequencyBand"], "resolutionDb": 0.1,
        "method": "centered periodic Hann; mean stereo power; peak bin and time pooling"
    })
}

#[cfg(test)]
#[path = "../../tests/unit/inspection/analysis.rs"]
mod tests;
