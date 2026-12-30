//! One source transaction per fader/pan gesture, with local preview and Escape cancellation.
use crate::{
    app::preview::Preview,
    document::project_edit::{MixValues, ProjectEdit},
    document::wire::DocumentOperation,
    mixer::strip::scale,
};
use gpui::*;

#[derive(Clone, PartialEq)]
pub enum Control {
    Level,
    Pan,
    Send {
        destination: String,
        pre: bool,
        sidechain: bool,
    },
    MasterSend,
}

impl Control {
    fn parameter(&self, instrument: bool) -> String {
        match self {
            Self::Pan => if instrument { "pan" } else { "balance" }.into(),
            Self::Level => "level".into(),
            Self::MasterSend => "masterSendRatio".into(),
            Self::Send { destination, .. } => format!("send.{destination}.ratio"),
        }
    }
    fn commit(&self, this: &mut Preview, owner: &str, instrument: bool, value: f64) {
        match self {
            Self::Pan => this.commit_mix(
                owner,
                instrument,
                MixValues {
                    pan: Some(value),
                    ..Default::default()
                },
            ),
            Self::Level => this.commit_mix(
                owner,
                instrument,
                MixValues {
                    level: Some(value),
                    ..Default::default()
                },
            ),
            Self::MasterSend => this.set_bus_master_send(owner, value),
            Self::Send {
                destination,
                pre,
                sidechain,
            } => this.set_bus_send(owner, destination, value, Some(*pre), Some(*sidechain)),
        }
    }
}
#[derive(Clone)]
pub struct Gesture {
    pub owner: String,
    pub instrument: bool,
    pub control: Control,
    pub original: f64,
    pub value: f64,
    pub last: Point<Pixels>,
    pan_axis: Option<Axis>,
    travel: f64,
}
#[derive(Default)]
pub struct MixerUi {
    pub gesture: Option<Gesture>,
    pub pending: Option<Gesture>,
    pub bounds: std::rc::Rc<std::cell::RefCell<std::collections::HashMap<String, Bounds<Pixels>>>>,
    pub insert: crate::mixer::inserts::insert::InsertUi,
}

/// Pick a comfortable direction once. Until the first two points accumulate,
/// leave the pointer origin alone. A short final nudge still counts on release.
fn pan_delta(axis: &mut Option<Axis>, dx: f64, dy: f64, released: bool) -> Option<f64> {
    if axis.is_none() && !released && dx.abs().max(dy.abs()) < 2. {
        return None;
    }
    let direction = axis.get_or_insert_with(|| {
        if dx.abs() >= dy.abs() {
            Axis::Horizontal
        } else {
            Axis::Vertical
        }
    });
    Some(match direction {
        Axis::Horizontal => dx,
        Axis::Vertical => dy,
    })
}

fn adjust(control: &Control, value: f64, delta: f64, travel: f64) -> f64 {
    if delta == 0. {
        return value;
    }
    match control {
        Control::Pan => (value + delta / 100.).clamp(-1., 1.),
        Control::Level => scale::gain(scale::position(value) + delta / travel.max(1.)),
        Control::Send { .. } | Control::MasterSend => {
            scale::send_gain(scale::send_position(value) + delta / travel.max(1.))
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
            self.preview_parameter(g.owner, g.control.parameter(g.instrument), g.original);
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
        let travel = self
            .document
            .mixer
            .bounds
            .borrow()
            .get(&format!("{owner}-level"))
            .map_or(130., |bounds| {
                f64::from(scale::travel(f32::from(bounds.size.height)))
            });
        self.start_mix_gesture(owner, instrument, control, original, travel, event);
    }
    pub fn start_mix_gesture(
        &mut self,
        owner: String,
        instrument: bool,
        control: Control,
        original: f64,
        travel: f64,
        event: &MouseDownEvent,
    ) {
        if !self.document_ready() {
            return;
        }
        if event.click_count == 2 {
            let reset = match control {
                Control::Pan => 0.,
                Control::Send { .. } => 0.5,
                _ => 1.,
            };
            if (reset - original).abs() > 1e-9 {
                control.commit(self, &owner, instrument, reset);
            }
            return;
        }
        self.document.mixer.gesture = Some(Gesture {
            travel,
            owner,
            instrument,
            control,
            original,
            value: original,
            last: event.position,
            pan_axis: None,
        });
    }
    pub fn move_mix(&mut self, event: &MouseMoveEvent) {
        let Some(g) = self.document.mixer.gesture.as_mut() else {
            return;
        };
        let dx = f64::from(f32::from(event.position.x - g.last.x));
        let dy = f64::from(f32::from(g.last.y - event.position.y));
        let delta = match g.control {
            Control::Level => dy,
            Control::Pan => {
                let Some(delta) =
                    pan_delta(&mut g.pan_axis, dx, dy, event.pressed_button.is_none())
                else {
                    return;
                };
                delta
            }
            Control::Send { .. } | Control::MasterSend => dx,
        };
        g.last = event.position;
        if delta.abs() < f64::EPSILON {
            return;
        }
        g.value = adjust(
            &g.control,
            g.value,
            delta * if event.modifiers.shift { 0.1 } else { 1. },
            g.travel,
        );
        let owner = g.owner.clone();
        let param = g.control.parameter(g.instrument);
        let value = g.value;
        self.preview_parameter(owner, param, value);
    }
    pub fn finish_mix(&mut self) {
        let Some(g) = self.document.mixer.gesture.take() else {
            return;
        };
        if (g.value - g.original).abs() < 1e-9 {
            self.preview_parameter(g.owner, g.control.parameter(g.instrument), g.original);
            return;
        }
        g.control.commit(self, &g.owner, g.instrument, g.value);
        if self.document.pending.is_some() {
            self.document.mixer.pending = Some(g);
        }
    }
    pub fn resolve_mix(&mut self, accepted: bool) {
        if let Some(g) = self.document.mixer.pending.take().filter(|_| !accepted) {
            self.preview_parameter(g.owner, g.control.parameter(g.instrument), g.original);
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
