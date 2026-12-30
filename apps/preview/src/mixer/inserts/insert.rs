//! Insert slot addressing and host actions shared by the strip rack and the Chain panel.
//! Every write reuses an existing Document transaction; no slot state is kept outside source.
use crate::{
    app::preview::Preview,
    document::configuration::wire::{ConfigurationEdit, HostEdit},
    document::wire::DocumentOperation,
    mixer::model::Strip,
    plugin::details::{DetailTarget, ParameterDetail},
    plugin::picker::Slot,
};
use gpui::{Bounds, Pixels};
use oxitone_graph::builtin_params::{insert_parameter, InsertParam};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

/// Where a slot is drawn; drag hit testing stays within the surface that started it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Surface {
    Rack,
    Chain,
}

/// Measured drop/drag zone: one insert slot, or a whole strip (rack) or Chain panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Zone {
    Insert(usize),
    Strip,
}

pub type SlotBounds = Rc<RefCell<HashMap<(Surface, String, Zone), Bounds<Pixels>>>>;

#[derive(Default)]
pub struct InsertUi {
    pub menu: Option<crate::mixer::inserts::menu::InsertMenu>,
    pub drag: Option<crate::mixer::inserts::drag::InsertDrag>,
    pub library: Option<crate::mixer::plugin_drop::PluginDrag>,
    pub bounds: SlotBounds,
    /// Measured slot-name widths, so rack planning shapes each name once.
    pub names: RefCell<HashMap<String, f32>>,
    /// Mix automation awaiting acceptance; survives the revision reset.
    pub reveal: Option<crate::mixer::automation::Reveal>,
}
impl InsertUi {
    /// Menus and drags address slots by index, so any new revision invalidates them.
    pub fn reset(&mut self) {
        self.menu = None;
        self.drag = None;
        self.library = None;
    }
}

impl Strip {
    fn insert_kind(&self) -> &'static str {
        if self.instrument {
            "channelInsert"
        } else {
            "busInsert"
        }
    }
    pub fn insert_target(&self, index: usize) -> DetailTarget {
        if self.instrument {
            DetailTarget::ChannelInsert(self.id.clone(), index)
        } else {
            DetailTarget::BusInsert(self.id.clone(), index)
        }
    }
    pub fn instrument_slot(&self) -> Slot {
        Slot {
            owner: self.id.clone(),
            target: "instrument".into(),
            instance: None,
            label: format!("{} · Instrument", self.name),
        }
    }
    pub fn insert_slot(&self, index: usize) -> Slot {
        Slot {
            owner: self.id.clone(),
            target: self.insert_kind().into(),
            instance: self.effects[index].instance.clone(),
            label: format!("{} · Insert {}", self.name, index + 1),
        }
    }
    pub fn add_slot(&self) -> Slot {
        Slot {
            owner: self.id.clone(),
            target: self.insert_kind().into(),
            instance: None,
            label: format!("{} · Add effect", self.name),
        }
    }
    /// Host wet/dry for one insert, shaped like the plugin window's host row.
    pub fn insert_mix(&self, index: usize) -> ParameterDetail {
        ParameterDetail {
            spec: insert_parameter(InsertParam::Mix),
            readout: crate::plugin::readout::Readout::Descriptor,
            value: self.effects[index].mix,
            explicit: true,
            host: true,
            automation: Vec::new(),
        }
    }
}

impl Preview {
    /// Toggle an insert's host bypass through the same configuration transaction as its panel.
    pub fn set_insert_bypass(&mut self, target: &DetailTarget, bypass: bool) {
        if !self.document_ready() {
            return;
        }
        let Some((site, usage)) = self.plugin_configuration_target(target) else {
            return;
        };
        self.document_request(DocumentOperation::Configuration {
            site,
            usage,
            edit: ConfigurationEdit::Host {
                values: HostEdit {
                    mix: None,
                    bypass: Some(bypass),
                },
            },
        });
    }
    /// Local mix during a host gesture or while its transaction is pending.
    pub fn insert_mix_value(&self, strip: &Strip, index: usize) -> f64 {
        let fallback = strip.effects[index].mix;
        let Some(instance) = &strip.effects[index].instance else {
            return fallback;
        };
        self.document
            .plugin
            .changes()
            .iter()
            .find(|c| c.host && c.parameter == "mix" && &c.identity == instance)
            .map_or(fallback, |c| c.value)
    }
}
