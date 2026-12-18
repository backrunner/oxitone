//! One source transaction per fader/pan gesture, with local preview and Escape cancellation.
use crate::{
    app::preview::Preview,
    document::project_edit::{MixValues, ProjectEdit},
    document::wire::DocumentOperation,
};
use gpui::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Control {
    Level,
    Pan,
}
#[derive(Clone)]
pub struct Gesture {
    pub owner: String,
    pub instrument: bool,
    pub control: Control,
    pub original: f64,
    pub value: f64,
    pub last: Point<Pixels>,
    travel: f64,
}
#[derive(Default)]
pub struct MixerUi {
    pub gesture: Option<Gesture>,
    pub pending: Option<Gesture>,
    pub bounds: std::rc::Rc<std::cell::RefCell<std::collections::HashMap<String, Bounds<Pixels>>>>,
    pub insert: crate::mixer::inserts::insert::InsertUi,
}

fn adjust(control: Control, value: f64, delta: f64, travel: f64) -> f64 {
    match control {
        Control::Pan => (value + delta / 100.).clamp(-1., 1.),
        Control::Level => {
            let db = (20. * value.max(0.001).log10() + delta * 66. / travel)
                .clamp(-60., 20. * 2_f64.log10());
            if db <= -60. {
                0.
            } else {
                10_f64.powf(db / 20.)
            }
        }
    }
}
impl Preview {
    pub fn preview_parameter(&self, entity_id: String, parameter_id: String, value: f64) {
        if !value.is_finite() {
            return;
        }
        let _ = self
            .backend
            .commands
            .send(crate::engine::backend::Command::PreviewParam(
                oxitone_render::ParameterEventInput {
                    entity_id,
                    parameter_id,
                    value,
                    at_frame: None,
                },
            ));
    }

    pub fn cancel_mix_gesture(&mut self) {
        if let Some(g) = self.document.mixer.gesture.take() {
            let param = match (g.instrument, g.control) {
                (_, Control::Level) => "level",
                (true, Control::Pan) => "pan",
                (false, Control::Pan) => "balance",
            };
            self.preview_parameter(g.owner, param.into(), g.original);
        }
    }

    pub fn mix_value(&self, owner: &str, control: Control, fallback: f64) -> f64 {
        self.document
            .mixer
            .gesture
            .as_ref()
            .or(self.document.mixer.pending.as_ref())
            .filter(|g| g.owner == owner && g.control == control)
            .map_or(fallback, |g| g.value)
    }
    pub fn begin_mix(
        &mut self,
        owner: String,
        instrument: bool,
        control: Control,
        original: f64,
        event: &MouseDownEvent,
    ) {
        if !self.document_ready() {
            return;
        }
        self.select_mixer(&owner);
        if event.click_count == 2 {
            self.commit_mix(
                &owner,
                instrument,
                match control {
                    Control::Level => MixValues {
                        level: Some(1.),
                        ..Default::default()
                    },
                    Control::Pan => MixValues {
                        pan: Some(0.),
                        ..Default::default()
                    },
                },
            );
            return;
        }
        let travel = self
            .document
            .mixer
            .bounds
            .borrow()
            .get(&format!("{owner}-level"))
            .map_or(130., |bounds| {
                f64::from(crate::mixer::meter::travel(f32::from(bounds.size.height)))
            });
        self.document.mixer.gesture = Some(Gesture {
            travel,
            owner,
            instrument,
            control,
            original,
            value: original,
            last: event.position,
        });
    }
    pub fn move_mix(&mut self, event: &MouseMoveEvent) {
        let Some(g) = self.document.mixer.gesture.as_mut() else {
            return;
        };
        let delta = match g.control {
            Control::Level => f64::from(f32::from(g.last.y - event.position.y)),
            Control::Pan => f64::from(f32::from(
                event.position.x - g.last.x + g.last.y - event.position.y,
            )),
        };
        g.value = adjust(
            g.control,
            g.value,
            delta * if event.modifiers.shift { 0.1 } else { 1. },
            g.travel,
        );
        g.last = event.position;
        let owner = g.owner.clone();
        let param = match (g.instrument, g.control) {
            (_, Control::Level) => "level",
            (true, Control::Pan) => "pan",
            (false, Control::Pan) => "balance",
        };
        let value = g.value;
        self.preview_parameter(owner, param.into(), value);
    }
    pub fn finish_mix(&mut self) {
        let Some(g) = self.document.mixer.gesture.take() else {
            return;
        };
        if (g.value - g.original).abs() < 1e-9 {
            let param = match (g.instrument, g.control) {
                (_, Control::Level) => "level",
                (true, Control::Pan) => "pan",
                (false, Control::Pan) => "balance",
            };
            self.preview_parameter(g.owner, param.into(), g.original);
            return;
        }
        let values = match g.control {
            Control::Level => MixValues {
                level: Some(g.value),
                ..Default::default()
            },
            Control::Pan => MixValues {
                pan: Some(g.value),
                ..Default::default()
            },
        };
        self.commit_mix(&g.owner, g.instrument, values);
        if self.document.pending.is_some() {
            self.document.mixer.pending = Some(g);
        }
    }
    pub fn commit_mix(&mut self, owner: &str, instrument: bool, values: MixValues) {
        let Some(order) = self
            .document
            .view
            .as_ref()
            .and_then(|v| v.arrangement_order.as_ref())
        else {
            return;
        };
        let owners = if instrument {
            &order.channels
        } else {
            &order.mixer_channels
        };
        let Some(index) = owners.iter().position(|id| id == owner) else {
            return;
        };
        let edit = if instrument {
            ProjectEdit::Channel { index, values }
        } else {
            ProjectEdit::Bus { index, values }
        };
        self.document_request(DocumentOperation::Project { edit });
    }
}
#[cfg(test)]
#[path = "../../../tests/unit/mixer/editing/edit.rs"]
mod tests;
