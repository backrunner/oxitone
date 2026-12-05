//! "Create automation clip" for any plugin, instrument, or insert host parameter:
//! one `automateParameter` transaction adds a Track with a flat Playlist clip at the
//! current normalized value (stepped for binary/enum parameters), then opens the editor.
use crate::{
    app::preview::Preview,
    document::wire::DocumentOperation,
    mixer::model::Strip,
    plugin::details::{DetailTarget, ParameterDetail},
};
use oxitone_core::wire::{ParameterScope, ParameterUnit};
use serde::{Deserialize, Serialize};

/// Instrument or effect insert addressed by builder order plus the plugin it must still contain.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AutomationTarget {
    Instrument {
        index: usize,
        plugin_id: String,
        plugin_version: String,
    },
    ChannelInsert {
        index: usize,
        slot: usize,
        plugin_id: String,
        plugin_version: String,
    },
    BusInsert {
        index: usize,
        slot: usize,
        plugin_id: String,
        plugin_version: String,
    },
    Project,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParameterAutomation {
    pub target: AutomationTarget,
    pub scope: String,
    pub parameter: String,
    /// Normalized 0..1 initial value of the flat curve.
    pub value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interpolation: Option<String>,
    pub start_beat: f64,
    pub duration_beats: f64,
    pub track_name: String,
}

/// Instance + parameter whose next newly created lane opens in the Automation editor once accepted.
pub struct Reveal {
    instance: String,
    parameter: String,
    host: bool,
    known: Vec<String>,
}

impl Preview {
    /// Operation for a flat mix clip spanning the arrangement, or `None` when not addressable.
    pub fn mix_automation_operation(
        &self,
        strip: &Strip,
        index: usize,
    ) -> Option<DocumentOperation> {
        let project = self.project.as_ref()?;
        let effect = strip.effects.get(index)?;
        let instance = effect.instance.as_deref()?;
        let detail = if strip.instrument {
            DetailTarget::ChannelInsert(strip.id.clone(), index)
        } else {
            DetailTarget::BusInsert(strip.id.clone(), index)
        };
        let (target, resolved_id, _, _) = self.resolve_automation_target(&detail)?;
        if resolved_id != instance {
            return None;
        }
        let end = project.plan.content_end_beat.to_f64();
        let track_name: String = format!("{} mix", effect.name).chars().take(256).collect();
        Some(DocumentOperation::AutomateParameter {
            edit: ParameterAutomation {
                target,
                scope: "effectHost".into(),
                parameter: "mix".into(),
                value: effect.mix.clamp(0., 1.),
                interpolation: None,
                start_beat: 0.,
                duration_beats: (end.ceil()).max(4.),
                track_name,
            },
        })
    }

    fn resolve_automation_target(
        &self,
        detail_target: &DetailTarget,
    ) -> Option<(AutomationTarget, String, String, String)> {
        let snapshot = &self.project.as_ref()?.snapshot;
        let order = self.document.view.as_ref()?.arrangement_order.as_ref()?;
        match detail_target {
            DetailTarget::Instrument(owner) => {
                let channel = snapshot.channels.iter().find(|c| c.id == *owner)?;
                let inst = &channel.instrument;
                Some((
                    AutomationTarget::Instrument {
                        index: order.channels.iter().position(|id| id == owner)?,
                        plugin_id: inst.plugin_id.clone(),
                        plugin_version: inst.plugin_version.clone(),
                    },
                    inst.instance_id.clone()?,
                    inst.plugin_id.clone(),
                    inst.plugin_version.clone(),
                ))
            }
            DetailTarget::ChannelInsert(owner, slot) => {
                let channel = snapshot.channels.iter().find(|c| c.id == *owner)?;
                let effect = channel.effect_chain.get(*slot)?;
                Some((
                    AutomationTarget::ChannelInsert {
                        index: order.channels.iter().position(|id| id == owner)?,
                        slot: *slot,
                        plugin_id: effect.plugin_id.clone(),
                        plugin_version: effect.plugin_version.clone(),
                    },
                    effect.instance_id.clone()?,
                    effect.plugin_id.clone(),
                    effect.plugin_version.clone(),
                ))
            }
            DetailTarget::BusInsert(owner, slot) => {
                let bus = snapshot.mixer_channels.iter().find(|b| b.id == *owner)?;
                let effect = bus.inserts.get(*slot)?;
                Some((
                    AutomationTarget::BusInsert {
                        index: order.mixer_channels.iter().position(|id| id == owner)?,
                        slot: *slot,
                        plugin_id: effect.plugin_id.clone(),
                        plugin_version: effect.plugin_version.clone(),
                    },
                    effect.instance_id.clone()?,
                    effect.plugin_id.clone(),
                    effect.plugin_version.clone(),
                ))
            }
        }
    }

    /// Operation for a flat clip targeting any automatable instrument/effect/host parameter.
    pub fn parameter_automation_operation(
        &self,
        detail_target: &DetailTarget,
        parameter: &ParameterDetail,
    ) -> Option<(DocumentOperation, String)> {
        if parameter.spec.automation != Some(true) {
            return None;
        }
        if matches!(detail_target, DetailTarget::Instrument(_)) && parameter.host {
            return None;
        }
        let project = self.project.as_ref()?;
        let (target, instance, plugin_id, plugin_version) =
            self.resolve_automation_target(detail_target)?;
        let end = project.plan.content_end_beat.to_f64();
        let plugin_name =
            crate::plugin::catalog::display_name(&project.plugins, &plugin_id, &plugin_version);
        let interpolation = (parameter.spec.unit == ParameterUnit::Enum).then(|| "step".to_owned());
        let track_name: String = format!("{plugin_name} {}", parameter.spec.label)
            .chars()
            .take(256)
            .collect();
        let op = DocumentOperation::AutomateParameter {
            edit: ParameterAutomation {
                target,
                scope: if parameter.host {
                    "effectHost".into()
                } else {
                    "plugin".into()
                },
                parameter: parameter.spec.id.clone(),
                value: f64::from(parameter.fraction()).clamp(0., 1.),
                interpolation,
                start_beat: 0.,
                duration_beats: (end.ceil()).max(4.),
                track_name,
            },
        };
        Some((op, instance))
    }

    /// Create an automation clip for any plugin/instrument/host parameter and open it in the editor.
    pub fn automate_plugin_parameter(
        &mut self,
        target: &DetailTarget,
        parameter: &ParameterDetail,
    ) {
        if !self.document_ready() {
            return;
        }
        let Some((operation, instance)) = self.parameter_automation_operation(target, parameter)
        else {
            return;
        };
        self.document.mixer.insert.reveal = Some(Reveal {
            instance,
            parameter: parameter.spec.id.clone(),
            host: parameter.host,
            known: parameter.automation.clone(),
        });
        self.document_request(operation);
    }

    /// Remember the lanes already bound to `instance` mix so the accepted one can be revealed.
    pub fn reveal_mix_automation(&mut self, instance: Option<String>, known: Vec<String>) {
        self.document.mixer.insert.reveal = instance.map(|instance| Reveal {
            instance,
            parameter: "mix".into(),
            host: true,
            known,
        });
    }

    /// After a new snapshot: open the Automation editor on the newly bound lane.
    pub fn reveal_new_automation(&mut self) {
        let Some(reveal) = &self.document.mixer.insert.reveal else {
            return;
        };
        let Some(project) = &self.project else {
            return;
        };
        let lane = project
            .snapshot
            .automation
            .iter()
            .find(|lane| {
                lane.target.entity_id == reveal.instance
                    && lane.target.parameter_id == reveal.parameter
                    && lane.target.scope
                        == Some(if reveal.host {
                            ParameterScope::EffectHost
                        } else {
                            ParameterScope::Plugin
                        })
                    && !reveal.known.contains(&lane.id)
            })
            .map(|lane| lane.id.clone());
        if let Some(lane) = lane {
            self.document.mixer.insert.reveal = None;
            self.document.automation.selected = Some(lane);
            self.document.automation.open = true;
            self.document
                .windows
                .focus(crate::workspace::windows::manager::WindowId::Automation);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AutomationTarget, ParameterAutomation};

    #[test]
    fn request_matches_the_document_protocol_shape() {
        let edit = ParameterAutomation {
            target: AutomationTarget::BusInsert {
                index: 1,
                slot: 0,
                plugin_id: "oxitone.delay".into(),
                plugin_version: "1.0.0".into(),
            },
            scope: "effectHost".into(),
            parameter: "mix".into(),
            value: 0.35,
            interpolation: None,
            start_beat: 0.,
            duration_beats: 16.,
            track_name: "Delay mix".into(),
        };
        let json = serde_json::to_value(&edit).unwrap();
        assert_eq!(json["target"]["kind"], "busInsert");
        assert_eq!(json["target"]["pluginVersion"], "1.0.0");
        assert_eq!(json["durationBeats"], 16.);
        assert_eq!(json["trackName"], "Delay mix");
        assert!(json.get("interpolation").is_none());

        let step_edit = ParameterAutomation {
            target: AutomationTarget::Instrument {
                index: 0,
                plugin_id: "oxitone.wavetable".into(),
                plugin_version: "1.0.0".into(),
            },
            scope: "plugin".into(),
            parameter: "oscA.wavetable".into(),
            value: 0.5,
            interpolation: Some("step".into()),
            start_beat: 0.,
            duration_beats: 8.,
            track_name: "Wavetable Wave".into(),
        };
        let step_json = serde_json::to_value(&step_edit).unwrap();
        assert_eq!(step_json["target"]["kind"], "instrument");
        assert_eq!(step_json["scope"], "plugin");
        assert_eq!(step_json["interpolation"], "step");
    }
}
