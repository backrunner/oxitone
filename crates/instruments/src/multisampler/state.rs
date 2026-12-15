//! Control-thread multisample mapping validation owned by `oxitone.multisampler`.
use std::collections::BTreeMap;

use oxitone_core::{codes, OxitoneError};
use oxitone_graph::StateSchemaId;
use serde::Deserialize;
use serde_json::Value;

pub const PLUGIN_ID: &str = "oxitone.multisampler";
pub const SCHEMA_ID: StateSchemaId = StateSchemaId::new("oxitone.multisampler.regions@1");

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub version: u8,
    pub regions: Vec<Region>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Region {
    pub resource: String,
    pub root_key: u8,
    pub key_range: [u8; 2],
    pub velocity_range: [u8; 2],
    #[serde(default = "unity")]
    pub gain: f64,
    /// Fine tuning of the recording in cents, as SFZ `tune`: positive raises its pitch.
    #[serde(default)]
    pub tune_cents: f64,
}

fn unity() -> f64 {
    1.
}

pub fn parse(
    value: &Value,
    resources: Option<&BTreeMap<String, String>>,
    path: &str,
) -> Result<(State, Vec<u16>), OxitoneError> {
    let invalid = |message: String| OxitoneError::with_path(codes::INVALID_PROJECT, message, path);
    let state: State = serde_json::from_value(value.clone()).map_err(|e| invalid(e.to_string()))?;
    if state.version != 1 || state.regions.is_empty() || state.regions.len() > 256 {
        return Err(invalid("expected version 1 and 1–256 regions".into()));
    }
    let mut lookup = vec![u16::MAX; 128 * 128];
    for (index, r) in state.regions.iter().enumerate() {
        let [lo, hi] = r.key_range;
        let [soft, loud] = r.velocity_range;
        if r.root_key > 127
            || lo > hi
            || hi > 127
            || soft < 1
            || soft > loud
            || loud > 127
            || !r.gain.is_finite()
            || !(0.0..=4.0).contains(&r.gain)
            || !r.tune_cents.is_finite()
            || !(-100.0..=100.0).contains(&r.tune_cents)
            || r.resource.is_empty()
            || r.resource.len() > 128
            || !resources.is_some_and(|res| res.contains_key(&r.resource))
        {
            return Err(invalid(format!(
                "invalid multisampler region {index} or missing resource"
            )));
        }
        for key in lo..=hi {
            for velocity in soft..=loud {
                let cell = &mut lookup[key as usize * 128 + velocity as usize];
                if *cell != u16::MAX {
                    return Err(invalid(format!("overlapping multisampler region {index}")));
                }
                *cell = index as u16;
            }
        }
    }
    Ok((state, lookup))
}

#[cfg(test)]
#[path = "../../tests/unit/multisampler/state.rs"]
mod state_tests;
