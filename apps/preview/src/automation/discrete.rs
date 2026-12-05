//! Discrete (binary / multi-state enum) scale resolution for the Automation editor.
use crate::engine::model::ViewProject;
use oxitone_core::wire::{
    AutomationLaneSpec, EffectRef, ParameterScope, ParameterSpec, ParameterUnit,
};
use oxitone_graph::{builtin_params, insert_params};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscreteScale {
    /// Display labels ordered from lowest state (`min`, 0.0) to highest (`max`, 1.0).
    pub labels: Vec<String>,
}

impl DiscreteScale {
    pub fn steps(&self) -> usize {
        self.labels.len()
    }

    /// Quantize a normalized `[0, 1]` value onto the nearest discrete state fraction.
    pub fn snap(&self, normalized: f64) -> f64 {
        let count = self.labels.len();
        if count <= 1 {
            return 0.;
        }
        let max_index = (count - 1) as f64;
        (normalized.clamp(0., 1.) * max_index).round() / max_index
    }

    /// Labels ordered top (`1.0`) to bottom (`0.0`), thinned to at most `max_labels` stops.
    pub fn axis_labels(&self, max_labels: usize) -> Vec<String> {
        let count = self.labels.len();
        if count <= max_labels || max_labels < 2 {
            return self.labels.iter().rev().cloned().collect();
        }
        let last = count - 1;
        let stops = max_labels - 1;
        (0..max_labels)
            .map(|i| {
                let idx = last - (i * last + stops / 2) / stops;
                self.labels[idx].clone()
            })
            .collect()
    }
}

/// Resolve a discrete step scale if `lane` targets a binary or multi-state enum parameter.
pub fn resolve(project: &ViewProject, lane: &AutomationLaneSpec) -> Option<DiscreteScale> {
    let (plugin_id, spec) = target_spec(project, lane)?;
    if spec.unit != ParameterUnit::Enum {
        return None;
    }
    let span = (spec.max - spec.min).round();
    if !span.is_finite() || span < 1. || span > 64. {
        return None;
    }
    let steps = span as usize + 1;
    let choice = plugin_id
        .as_deref()
        .map(|id| crate::plugin::controls::builtin::choice_labels(id, &spec.id))
        .unwrap_or(&[]);
    let labels = if choice.len() == steps {
        choice.iter().map(|s| (*s).to_owned()).collect()
    } else if spec.min == 0. && spec.max == 1. {
        match spec.id.as_str() {
            "bypass" => vec!["Enabled".into(), "Bypassed".into()],
            "mute" => vec!["Active".into(), "Muted".into()],
            _ => vec!["Off".into(), "On".into()],
        }
    } else {
        (0..steps)
            .map(|i| format!("{}", spec.min.round() as i64 + i as i64))
            .collect()
    };
    Some(DiscreteScale { labels })
}

fn target_spec(
    project: &ViewProject,
    lane: &AutomationLaneSpec,
) -> Option<(Option<String>, ParameterSpec)> {
    let target = &lane.target;
    let entity = target.entity_id.as_str();
    let param = target.parameter_id.as_str();
    for channel in &project.snapshot.channels {
        let inst = &channel.instrument;
        if inst.instance_id.as_deref() == Some(entity) {
            let spec = lookup_plugin_param(
                project,
                &inst.plugin_id,
                &inst.plugin_version,
                inst.instance_id.as_deref(),
                param,
            )?;
            return Some((Some(inst.plugin_id.clone()), spec));
        }
        if let Some(found) = lookup_effect_param(project, lane, &channel.id, &channel.effect_chain)
        {
            return Some(found);
        }
        if channel.id == entity {
            if let Some(spec) =
                builtin_params::find_parameter(builtin_params::BuiltinEntityKind::Channel, param)
            {
                return Some((None, spec));
            }
            let spec = lookup_plugin_param(
                project,
                &inst.plugin_id,
                &inst.plugin_version,
                inst.instance_id.as_deref(),
                param,
            )?;
            return Some((Some(inst.plugin_id.clone()), spec));
        }
    }
    for bus in &project.snapshot.mixer_channels {
        if let Some(found) = lookup_effect_param(project, lane, &bus.id, &bus.inserts) {
            return Some(found);
        }
        if bus.id == entity {
            let spec = builtin_params::find_parameter(
                builtin_params::BuiltinEntityKind::MixerChannel,
                param,
            )?;
            return Some((None, spec));
        }
    }
    None
}

fn lookup_effect_param(
    project: &ViewProject,
    lane: &AutomationLaneSpec,
    owner_id: &str,
    effects: &[EffectRef],
) -> Option<(Option<String>, ParameterSpec)> {
    let target = &lane.target;
    let (index, param, host) = if target.entity_id == owner_id {
        let (index, parsed) = insert_params::parse(&target.parameter_id)?;
        match parsed {
            insert_params::InsertParameter::Mix => (index, "mix", true),
            insert_params::InsertParameter::Bypass => (index, "bypass", true),
            insert_params::InsertParameter::Plugin(id) => (index, id, false),
        }
    } else {
        (
            effects
                .iter()
                .position(|e| e.instance_id.as_deref() == Some(target.entity_id.as_str()))?,
            target.parameter_id.as_str(),
            target.scope == Some(ParameterScope::EffectHost),
        )
    };
    let effect = effects.get(index)?;
    if host {
        let kind = match param {
            "mix" => builtin_params::InsertParam::Mix,
            "bypass" => builtin_params::InsertParam::Bypass,
            _ => return None,
        };
        return Some((
            Some(effect.plugin_id.clone()),
            builtin_params::insert_parameter(kind),
        ));
    }
    let spec = lookup_plugin_param(
        project,
        &effect.plugin_id,
        &effect.plugin_version,
        effect.instance_id.as_deref(),
        param,
    )?;
    Some((Some(effect.plugin_id.clone()), spec))
}

fn lookup_plugin_param(
    project: &ViewProject,
    plugin_id: &str,
    plugin_version: &str,
    instance_id: Option<&str>,
    parameter: &str,
) -> Option<ParameterSpec> {
    project
        .plugins
        .get(&(plugin_id.into(), plugin_version.into()))?
        .descriptor_for(instance_id)
        .parameters
        .iter()
        .find(|spec| spec.id == parameter)
        .cloned()
}
