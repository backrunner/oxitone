use oxitone_core::OxitoneError;
use rustfft::FftPlanner;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;

use super::{
    invalid,
    spectrum::{column, Spectrum},
    timeline::Timeline,
};
use crate::{
    loudness::FileMeter,
    wav::{check_wav_size, WavBitDepth, WavWriter},
};

#[derive(Clone, Copy, Default)]
pub(super) struct Level {
    frames: u64,
    energy: f64,
    mid: f64,
    side: f64,
    peak: f64,
}
impl Level {
    pub fn push(&mut self, l: f64, r: f64) {
        self.frames += 1;
        self.energy += (l * l + r * r) * 0.5;
        self.mid += ((l + r) * 0.5).powi(2);
        self.side += ((l - r) * 0.5).powi(2);
        self.peak = self.peak.max(l.abs()).max(r.abs());
    }
    fn power(&self, sum: f64) -> Option<f64> {
        (sum > 0.).then(|| 10. * (sum / self.frames as f64).log10())
    }
    pub fn rms(&self) -> Option<f64> {
        self.power(self.energy)
    }
    pub fn peak_db(&self) -> Option<f64> {
        (self.peak > 0.).then(|| 20. * self.peak.log10())
    }
    fn json(&self) -> Value {
        json!({
            "rmsDbfs": self.rms(), "peakDbfs": self.peak_db(),
            "midRmsDbfs": self.power(self.mid), "sideRmsDbfs": self.power(self.side)
        })
    }
}

pub(super) struct Measurement {
    pub name: String,
    pub tap: Value,
    pub latency: u64,
    pub spectrum: Option<Spectrum>,
    pub columns: Vec<Level>,
    regions: Vec<Level>,
    region_index: usize,
    total: Level,
    meter: FileMeter,
    writer: Option<WavWriter>,
    pub audio: Option<String>,
    hash: Sha256,
    interleaved: Vec<u8>,
}
impl Measurement {
    pub fn rms(&self) -> Option<f64> {
        self.total.rms()
    }
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        dir: &Path,
        index: usize,
        name: String,
        tap: Value,
        latency: u64,
        timeline: &Timeline,
        block: usize,
        spectrum: bool,
        audio: bool,
        planner: &mut FftPlanner<f32>,
    ) -> Result<Self, OxitoneError> {
        let length = timeline.end - timeline.start;
        let audio = audio.then(|| format!("signal-{index}.wav"));
        let writer = audio
            .as_ref()
            .map(|file| {
                check_wav_size(length, 2, WavBitDepth::Float32)?;
                WavWriter::create(
                    &dir.join(file),
                    timeline.rate,
                    WavBitDepth::Float32,
                    None,
                    block,
                )
            })
            .transpose()?;
        Ok(Self {
            name,
            tap,
            latency,
            spectrum: spectrum
                .then(|| Spectrum::new(timeline.rate, length, timeline.columns, planner)),
            columns: vec![Level::default(); timeline.columns],
            regions: vec![Level::default(); timeline.bars.len()],
            region_index: 0,
            total: Level::default(),
            meter: FileMeter::new(timeline.rate, block),
            writer,
            audio,
            hash: Sha256::new(),
            interleaved: Vec::with_capacity(block * 8),
        })
    }
    pub fn write(
        &mut self,
        start: u64,
        l: &[f32],
        r: &[f32],
        timeline: &Timeline,
    ) -> Result<(), OxitoneError> {
        if !l.iter().chain(r).all(|v| v.is_finite()) {
            return Err(invalid(format!("non-finite PCM at {}", self.name)));
        }
        if let Some(writer) = &mut self.writer {
            writer.write_block(l, r)?;
        }
        self.meter.add_block(l, r);
        if let Some(spectrum) = &mut self.spectrum {
            spectrum.push(l, r);
        }
        self.interleaved.clear();
        for (index, (&l, &r)) in l.iter().zip(r).enumerate() {
            self.interleaved.extend_from_slice(&l.to_le_bytes());
            self.interleaved.extend_from_slice(&r.to_le_bytes());
            let frame = start + index as u64;
            if frame >= timeline.edges[self.region_index + 1] {
                self.region_index += 1;
            }
            let col = column(
                frame - timeline.start,
                timeline.end - timeline.start,
                timeline.columns,
            );
            let (l, r) = (f64::from(l), f64::from(r));
            self.columns[col].push(l, r);
            self.regions[self.region_index].push(l, r);
            self.total.push(l, r);
        }
        self.hash.update(&self.interleaved);
        Ok(())
    }
    pub fn finish(&mut self) -> Result<(), OxitoneError> {
        if let Some(writer) = self.writer.take() {
            writer.finish()?;
        }
        if let Some(spectrum) = &mut self.spectrum {
            spectrum.finish();
        }
        Ok(())
    }
    pub fn summary(&self, index: usize) -> Value {
        let (peak, tp, lufs) = self.meter.finish();
        json!({
            "signalIndex": index, "name": self.name, "tap": self.tap, "latencyFrames": self.latency.to_string(),
            "pcmSha256": oxitone_core::digest::sha256_text(self.hash.clone().finalize()),
            "digitalSilence": self.total.peak==0., "rmsDbfs": self.total.rms(),
            "midRmsDbfs": self.total.power(self.total.mid), "sideRmsDbfs": self.total.power(self.total.side),
            "peakDbfs": peak.is_finite().then_some(peak), "truePeakDbfs": tp.is_finite().then_some(tp),
            "integratedLufs": lufs.is_finite().then_some(lufs),
            "spectrum": self.spectrum.as_ref().map(|_|format!("signal-{index}.png")), "audio": self.audio
        })
    }
    pub fn detail(&self, rate: u32) -> Value {
        let (bands, columns) = self.spectrum.as_ref().map(|s| s.band_peaks(rate)).unzip();
        json!({"regions":self.regions.iter().map(Level::json).collect::<Vec<_>>(),
            "columnRmsDbfs":self.columns.iter().map(Level::rms).collect::<Vec<_>>(),
            "bandPeaksDbfs":bands,"columnBandPeaksDbfs":columns})
    }
}
