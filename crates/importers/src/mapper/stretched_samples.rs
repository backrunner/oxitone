//! Versions of imported samples with a musical length and a transposition.

use std::collections::BTreeMap;
use std::path::Path;

use oxitone_core::wire::{CacheSampleRequest, SampleRef};
use oxitone_core::{Beat, OxitoneError, PROTOCOL_VERSION};
use oxitone_samples::cache_transposed_sample;

/// Playback speed that transposes by `cents`.
pub(super) fn pitch_ratio(cents: i32) -> f64 {
    (f64::from(cents) / 1200.0).exp2()
}

/// One sample per distinct source, transposition and length.
pub(super) struct StretchedSamples<'a> {
    output_dir: &'a Path,
    next_id: usize,
    samples: Vec<SampleRef>,
    ids: BTreeMap<(String, i32, (i64, u32)), String>,
    transposed: BTreeMap<(String, i32), SampleRef>,
}

impl<'a> StretchedSamples<'a> {
    pub fn new(existing: &[SampleRef], output_dir: &'a Path) -> Self {
        Self {
            output_dir,
            next_id: existing.len() + 1,
            samples: Vec::new(),
            ids: BTreeMap::new(),
            transposed: BTreeMap::new(),
        }
    }

    /// ID of `source` transposed by `cents` with `length` as its musical length.
    pub fn resolve(
        &mut self,
        source: &SampleRef,
        length: Beat,
        cents: i32,
        labels: &mut BTreeMap<String, String>,
    ) -> Result<String, OxitoneError> {
        let size = (length.numerator(), length.denominator());
        let key = (source.id.clone(), cents, size);
        if let Some(id) = self.ids.get(&key) {
            return Ok(id.clone());
        }
        let mut sample = self.transpose(source, cents)?;
        sample.id = format!("smp_{:04}", self.next_id);
        sample.musical_length_beats = Some(length);
        self.next_id += 1;
        if let Some(label) = labels.get(&source.id) {
            let label = match cents {
                0 => label.clone(),
                _ => format!("{label} {cents:+} cents"),
            };
            labels.insert(sample.id.clone(), label);
        }
        self.ids.insert(key, sample.id.clone());
        self.samples.push(sample.clone());
        Ok(sample.id)
    }

    /// The same frames at a scaled sample rate: stretching them back to length keeps the new pitch.
    fn transpose(&mut self, source: &SampleRef, cents: i32) -> Result<SampleRef, OxitoneError> {
        if cents == 0 {
            return Ok(source.clone());
        }
        let key = (source.id.clone(), cents);
        if let Some(sample) = self.transposed.get(&key) {
            return Ok(sample.clone());
        }
        let request = CacheSampleRequest {
            protocol_version: PROTOCOL_VERSION.to_string(),
            path: self
                .output_dir
                .join(&source.asset_uri)
                .display()
                .to_string(),
            cache_dir: self.output_dir.join("assets").display().to_string(),
        };
        let cached = cache_transposed_sample(&request, pitch_ratio(cents))?;
        let sample = SampleRef {
            asset_uri: format!("assets/{}.wav", cached.sha256),
            sha256: cached.sha256,
            sample_rate: cached.sample_rate,
            ..source.clone()
        };
        self.transposed.insert(key, sample.clone());
        Ok(sample)
    }

    pub fn into_samples(self) -> Vec<SampleRef> {
        self.samples
    }
}
