//! "Create automation clip" for an insert's wet/dry: one `automateParameter` transaction adds
//! a Track with a flat Playlist clip at the current value, then the editor opens on its lane.
use crate::{document_wire::DocumentOperation, mixer_model::Strip, ui::Preview};
use serde::{Deserialize, Serialize};

/// Insert addressed by builder order plus the plugin it must still contain.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AutomationTarget {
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
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParameterAutomation {
    pub target: AutomationTarget,
    pub scope: String,
    pub parameter: String,
    /// Normalized initial value of the flat curve.
    pub value: f64,
    pub start_beat: f64,
    pub duration_beats: f64,
    pub track_name: String,
}

/// Instance whose next new mix lane opens in the Automation editor once accepted.
pub struct Reveal {
    instance: String,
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
        let order = self.document.view.as_ref()?.arrangement_order.as_ref()?;
        let effect = strip.effects.get(index)?;
        let instance = effect.instance.as_deref()?;
        let snapshot = &project.snapshot;
        let reference = if strip.instrument {
            snapshot
                .channels
                .iter()
                .find(|c| c.id == strip.id)?
                .effect_chain
                .get(index)
        } else {
            snapshot
                .mixer_channels
                .iter()
                .find(|b| b.id == strip.id)?
                .inserts
                .get(index)
        }
        .filter(|e| e.instance_id.as_deref() == Some(instance))?;
        let (plugin_id, plugin_version) = (
            reference.plugin_id.clone(),
            reference.plugin_version.clone(),
        );
        let target = if strip.instrument {
            AutomationTarget::ChannelInsert {
                index: order.channels.iter().position(|id| id == &strip.id)?,
                slot: index,
                plugin_id,
                plugin_version,
            }
        } else {
            AutomationTarget::BusInsert {
                index: order.mixer_channels.iter().position(|id| id == &strip.id)?,
                slot: index,
                plugin_id,
                plugin_version,
            }
        };
        let end = project.plan.content_end_beat.to_f64();
        Some(DocumentOperation::AutomateParameter {
            edit: ParameterAutomation {
                target,
                scope: "effectHost".into(),
                parameter: "mix".into(),
                value: effect.mix.clamp(0., 1.),
                start_beat: 0.,
                duration_beats: (end.ceil()).max(4.),
                track_name: format!("{} mix", effect.name),
            },
        })
    }
    /// Remember the lanes already bound to `instance` so the accepted one can be revealed.
    pub fn reveal_mix_automation(&mut self, instance: Option<String>, known: Vec<String>) {
        self.document.mixer.insert.reveal = instance.map(|instance| Reveal { instance, known });
    }
    /// After a new snapshot: open the Automation editor on a newly bound mix lane.
    pub fn reveal_new_automation(&mut self) {
        let Some(reveal) = &self.document.mixer.insert.reveal else {
            return;
        };
        let Some(project) = &self.project else {
            return;
        };
        let lane = crate::mixer_model::strips(project)
            .iter()
            .flat_map(|s| &s.effects)
            .find(|e| e.instance.as_deref() == Some(reveal.instance.as_str()))
            .and_then(|e| e.mix_lanes.iter().find(|l| !reveal.known.contains(l)))
            .cloned();
        if let Some(lane) = lane {
            self.document.mixer.insert.reveal = None;
            self.document.automation.selected = Some(lane);
            self.document.automation.open = true;
            self.document
                .windows
                .focus(crate::window_manager::WindowId::Automation);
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
            start_beat: 0.,
            duration_beats: 16.,
            track_name: "Delay mix".into(),
        };
        let json = serde_json::to_value(&edit).unwrap();
        assert_eq!(json["target"]["kind"], "busInsert");
        assert_eq!(json["target"]["pluginVersion"], "1.0.0");
        assert_eq!(json["durationBeats"], 16.);
        assert_eq!(json["trackName"], "Delay mix");
    }
}
