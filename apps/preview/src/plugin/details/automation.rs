//! Link an accepted snapshot's lanes to this slot in document order. The inspector
//! only needs their IDs. Evaluating or ordering automation stays with the engine.
use super::DetailTarget;
use oxitone_core::wire::{AutomationLaneSpec, ParameterScope};
use oxitone_graph::builtin_params::{find_parameter, BuiltinEntityKind};
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Links<'a> {
    host: HashMap<&'a str, Vec<String>>,
    plugin: HashMap<&'a str, Vec<String>>,
}

impl<'a> Links<'a> {
    pub(super) fn index(
        lanes: &'a [AutomationLaneSpec],
        slot: &DetailTarget,
        instance: Option<&str>,
    ) -> Self {
        let mut links = Self::default();
        if lanes.is_empty() {
            return links;
        }
        let prefix = slot.slot().map(|index| format!("insert.{index}."));
        for lane in lanes {
            let target = &lane.target;
            let id = target.parameter_id.as_str();
            let (group, key) = match target.scope {
                Some(_) if Some(target.entity_id.as_str()) != instance => continue,
                Some(ParameterScope::Plugin) => (&mut links.plugin, id),
                Some(ParameterScope::EffectHost) => (&mut links.host, id),
                None if target.entity_id != slot.owner() => continue,
                None => {
                    if let Some(prefix) = &prefix {
                        let Some(path) = id.strip_prefix(prefix) else {
                            continue;
                        };
                        match path.strip_prefix("parameter.") {
                            Some(key) => (&mut links.plugin, key),
                            None => (&mut links.host, path),
                        }
                    } else {
                        // An unscoped channel parameter takes priority over an
                        // instrument parameter with the same name.
                        if find_parameter(BuiltinEntityKind::Channel, id).is_some() {
                            continue;
                        }
                        (&mut links.plugin, id)
                    }
                }
            };
            group.entry(key).or_default().push(lane.id.clone());
        }
        links
    }

    pub(super) fn take(&mut self, scope: ParameterScope, key: &str) -> Vec<String> {
        match scope {
            ParameterScope::Plugin => self.plugin.remove(key),
            ParameterScope::EffectHost => self.host.remove(key),
        }
        .unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/details/automation.rs"]
mod tests;
