//! Semantic routing & structural entity actions emitted via DocumentOperation::Project.
use crate::{
    app::preview::Preview, document::project_edit::ProjectEdit, document::wire::DocumentOperation,
};

impl Preview {
    fn bus_order_index(&self, id: &str) -> Option<usize> {
        self.document
            .view
            .as_ref()?
            .arrangement_order
            .as_ref()?
            .mixer_channels
            .iter()
            .position(|entry| entry == id)
    }

    fn channel_order_index(&self, id: &str) -> Option<usize> {
        self.document
            .view
            .as_ref()?
            .arrangement_order
            .as_ref()?
            .channels
            .iter()
            .position(|entry| entry == id)
    }

    pub fn set_bus_send(
        &mut self,
        source_bus_id: &str,
        dest_bus_id: &str,
        ratio: f64,
        pre_fader: Option<bool>,
        sidechain: Option<bool>,
    ) {
        let (Some(index), Some(destination_index)) = (
            self.bus_order_index(source_bus_id),
            self.bus_order_index(dest_bus_id),
        ) else {
            return;
        };
        self.document_request(DocumentOperation::Project {
            edit: ProjectEdit::BusSend {
                index,
                destination_index,
                ratio: ratio.clamp(0.0, 2.0),
                pre_fader,
                sidechain,
            },
        });
    }

    pub fn remove_bus_send(&mut self, source_bus_id: &str, dest_bus_id: &str) {
        let (Some(index), Some(destination_index)) = (
            self.bus_order_index(source_bus_id),
            self.bus_order_index(dest_bus_id),
        ) else {
            return;
        };
        self.document_request(DocumentOperation::Project {
            edit: ProjectEdit::RemoveBusSend {
                index,
                destination_index,
            },
        });
    }

    pub fn set_bus_master_send(&mut self, bus_id: &str, ratio: f64) {
        let Some(index) = self.bus_order_index(bus_id) else {
            return;
        };
        self.document_request(DocumentOperation::Project {
            edit: ProjectEdit::BusMasterSend {
                index,
                ratio: ratio.clamp(0.0, 2.0),
            },
        });
    }

    pub fn route_channel_to_bus(&mut self, channel_id: &str, bus_id: &str) {
        let (Some(index), Some(bus_index)) = (
            self.channel_order_index(channel_id),
            self.bus_order_index(bus_id),
        ) else {
            return;
        };
        self.document_request(DocumentOperation::Project {
            edit: ProjectEdit::ChannelRoute {
                index,
                mixer_channel_index: Some(bus_index),
                swing: None,
            },
        });
    }

    pub fn create_channel(&mut self) {
        self.document_request(DocumentOperation::Project {
            edit: ProjectEdit::CreateChannel {
                name: None,
                mixer_channel_index: None,
                instrument: None,
            },
        });
    }

    pub fn create_bus(&mut self) {
        self.document_request(DocumentOperation::Project {
            edit: ProjectEdit::CreateBus { name: None },
        });
    }

    pub fn remove_mixer_strip(&mut self, id: &str, instrument: bool) {
        if !instrument && id == "mix_master" {
            return;
        }
        let edit = if instrument {
            let Some(index) = self.channel_order_index(id) else {
                return;
            };
            ProjectEdit::RemoveChannel { index }
        } else {
            let Some(index) = self.bus_order_index(id) else {
                return;
            };
            ProjectEdit::RemoveBus { index }
        };
        self.document_request(DocumentOperation::Project { edit });
    }
}
