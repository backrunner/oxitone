//! `InstrumentRef.state` validation (04-api-contracts.md). Only plugins whose
//! descriptor declares a state schema may carry state.

use std::collections::{BTreeMap, HashSet};

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::ProjectSnapshot;

use crate::descriptor::SLICER_STATE_SCHEMA_ID;
use crate::registry::PluginRegistry;

fn invalid(path: &str, message: impl Into<String>) -> OxitoneError {
    OxitoneError::with_path(codes::INVALID_PROJECT, message, path)
}

fn check_mapped_resources<'a>(
    path: &str,
    resources: Option<&BTreeMap<String, String>>,
    keys: impl Iterator<Item = &'a str>,
    sample_ids: &HashSet<&str>,
    kind: &str,
) -> Result<(), OxitoneError> {
    let resources = resources.expect("validated resources");
    for key in keys {
        let id = &resources[key];
        if !sample_ids.contains(id.as_str()) {
            return Err(invalid(path, format!("unknown {kind} sample {id:?}")));
        }
    }
    Ok(())
}

pub(super) fn validate_states(
    snapshot: &ProjectSnapshot,
    registry: &PluginRegistry,
) -> Result<(), OxitoneError> {
    let sample_ids: HashSet<&str> = snapshot.samples.iter().map(|s| s.id.as_str()).collect();
    let sample_frames = |id: &str| {
        snapshot
            .samples
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.frames)
    };
    for (i, channel) in snapshot.channels.iter().enumerate() {
        let path = format!("$.channels[{i}].instrument.state");
        let Some(state) = &channel.instrument.state else {
            if matches!(
                channel.instrument.plugin_id.as_str(),
                crate::multisampler::PLUGIN_ID | crate::drumkit::PLUGIN_ID
            ) {
                return Err(invalid(
                    &path,
                    format!("{} requires region state", channel.instrument.plugin_id),
                ));
            }
            continue;
        };
        let descriptor = registry
            .instance_descriptor(
                &channel.instrument.plugin_id,
                &channel.instrument.plugin_version,
                channel.instrument.instance_id.as_deref(),
            )
            .expect("instrument references are validated before state");
        let schema = descriptor.state_schema.as_ref();
        if schema.is_none() && !descriptor.capabilities.supports_state {
            return Err(invalid(
                &path,
                format!(
                    "plugin {:?} declares no state schema and cannot carry state",
                    channel.instrument.plugin_id
                ),
            ));
        }
        if schema == Some(&SLICER_STATE_SCHEMA_ID) {
            if channel.instrument.parameters.contains_key("tempoFactor") {
                return Err(invalid(
                    &path,
                    "tempoFactor is reserved for the host; use state.tempoSync",
                ));
            }
            super::slicer_state::check_slicer_state(&path, state, &sample_ids, sample_frames)?;
        } else if schema == Some(&crate::multisampler::SCHEMA_ID) {
            let (bank, _) =
                crate::multisampler::parse(state, channel.instrument.resources.as_ref(), &path)?;
            check_mapped_resources(
                &path,
                channel.instrument.resources.as_ref(),
                bank.regions.iter().map(|r| r.resource.as_str()),
                &sample_ids,
                "multisampler",
            )?;
        } else if schema == Some(&crate::drumkit::SCHEMA_ID) {
            let (kit, _) =
                crate::drumkit::parse(state, channel.instrument.resources.as_ref(), &path)?;
            check_mapped_resources(
                &path,
                channel.instrument.resources.as_ref(),
                kit.regions.iter().map(|r| r.resource.as_str()),
                &sample_ids,
                "drumkit",
            )?;
        }
    }
    Ok(())
}
