//! Local UI state for the optional MCP / module Generators window and Arrangement launch.
use crate::{
    app::preview::Preview,
    generator::wire::{GeneratorAction, GeneratorCatalogEntry, GeneratorClipRef},
    playlist::edit::ResourceKind,
    workspace::windows::manager::WindowId,
};
use gpui::{ScrollHandle, UniformListScrollHandle};
use serde_json::Value;
use std::collections::BTreeMap;
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GeneratorInputTarget {
    StartBeat,
    DurationBeats,
    McpId,
    McpName,
    McpUrl,
    McpTokenEnv,
    McpCommand,
    McpArgs,
    Field(String),
}

pub type GeneratorAreas = Rc<RefCell<BTreeMap<String, gpui::Bounds<gpui::Pixels>>>>;

pub struct GeneratorUi {
    pub open: bool,
    pub selected_generator: Option<String>,
    pub selected_action: Option<String>,
    pub(crate) picker: Option<super::picker::Picker>,
    pub adding_mcp: bool,
    pub mcp_transport: String,
    pub mcp_id: String,
    pub mcp_name: String,
    pub mcp_url: String,
    pub mcp_token_env: String,
    pub mcp_command: String,
    pub mcp_args: String,
    pub start_beat: String,
    pub duration_beats: String,
    pub target_track: Option<usize>,
    pub reference_audio: bool,
    pub fit_mode: String,
    pub mute_source_clip: bool,
    pub add_mcp_pending: Option<String>,
    pub field_values: BTreeMap<String, BTreeMap<String, Value>>,
    pub active_input: Option<super::input::FieldEditor>,
    pub areas: Option<GeneratorAreas>,
    pub error: Option<String>,
    pub scroll: ScrollHandle,
    pub take_scroll: UniformListScrollHandle,
    pub job_scroll: UniformListScrollHandle,
}

impl Default for GeneratorUi {
    fn default() -> Self {
        Self {
            open: false,
            selected_generator: None,
            selected_action: None,
            picker: None,
            adding_mcp: false,
            mcp_transport: "http".into(),
            mcp_id: String::new(),
            mcp_name: String::new(),
            mcp_url: String::new(),
            mcp_token_env: String::new(),
            mcp_command: String::new(),
            mcp_args: String::new(),
            start_beat: "0".into(),
            duration_beats: "16".into(),
            target_track: None,
            reference_audio: true,
            fit_mode: "stretch".into(),
            mute_source_clip: true,
            add_mcp_pending: None,
            field_values: BTreeMap::new(),
            active_input: None,
            areas: Default::default(),
            error: None,
            scroll: ScrollHandle::new(),
            take_scroll: UniformListScrollHandle::new(),
            job_scroll: UniformListScrollHandle::new(),
        }
    }
}

impl Preview {
    pub fn prefill_suno_mcp(&mut self) {
        let ui = &mut self.document.generators;
        ui.adding_mcp = true;
        ui.picker = None;
        ui.scroll.set_offset(gpui::Point::default());
        ui.mcp_transport = "http".into();
        ui.mcp_id = "oxitone.suno".into();
        ui.mcp_name = "Suno MCP".into();
        ui.mcp_url = "https://api.suno.com/mcp".into();
        ui.mcp_token_env = "SUNO_MCP_TOKEN".into();
        ui.active_input = None;
        ui.error = None;
    }

    pub fn effective_target_track(&self) -> Option<usize> {
        self.document.generators.target_track.filter(|&index| {
            self.project
                .as_ref()
                .is_some_and(|p| index < p.snapshot.tracks.len())
        })
    }

    pub fn open_generator_for_arrangement(&mut self, transform: bool) {
        let _ = self.commit_generator_field();
        let (start, length) = if self.loop_enabled && self.loop_end > self.loop_start {
            (self.loop_start, self.loop_end - self.loop_start)
        } else {
            let beat = self
                .project
                .as_ref()
                .map_or(0., |p| p.beat(self.cue_frame).max(0.));
            ((beat * 4.).round() / 4., 16.)
        };
        let order = self
            .document
            .view
            .as_ref()
            .and_then(|v| v.arrangement_order.as_ref());
        let selected_clip_bounds = transform
            .then(|| {
                self.selected_placements()
                    .into_iter()
                    .find(|c| c.kind == ResourceKind::Sample)
                    .map(|c| (c.start, c.length))
            })
            .flatten();
        let target_track = self
            .document
            .playlist
            .cursor_track
            .as_ref()
            .and_then(|id| order.and_then(|o| o.tracks.iter().position(|t| t == id)));
        let ui = &mut self.document.generators;
        ui.open = true;
        ui.picker = None;
        ui.active_input = None;
        ui.error = None;
        ui.target_track = target_track;
        let (target_start, target_length) = selected_clip_bounds.unwrap_or((start, length));
        ui.start_beat = format!("{:.4}", target_start)
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned();
        ui.duration_beats = format!("{:.4}", target_length.max(0.25))
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned();
        if transform {
            if let Some(action_id) = self
                .active_generator()
                .and_then(|g| g.actions.iter().find(|a| a.kind == "transformAudio"))
                .map(|a| a.id.clone())
            {
                self.document.generators.selected_action = Some(action_id);
            }
        } else if let Some(entry) = self.active_generator() {
            if self
                .active_generator_action(entry)
                .is_some_and(|a| a.kind == "transformAudio")
            {
                if let Some(next_id) = entry
                    .actions
                    .iter()
                    .find(|a| a.kind != "transformAudio")
                    .map(|a| a.id.clone())
                {
                    self.document.generators.selected_action = Some(next_id);
                }
            }
        }
        self.document
            .generators
            .scroll
            .set_offset(gpui::Point::default());
        self.document.windows.focus(WindowId::Generators);
    }

    pub fn selected_sample_clip_ref(&self) -> Option<GeneratorClipRef> {
        let clip_ui = self
            .selected_placements()
            .into_iter()
            .find(|c| c.kind == ResourceKind::Sample)?;
        let order = self
            .document
            .view
            .as_ref()
            .and_then(|v| v.arrangement_order.as_ref())?;
        let clip = order.sample_clips.iter().position(|id| id == &clip_ui.id)?;
        let sample = order
            .samples
            .iter()
            .position(|id| id == &clip_ui.resource)?;
        Some(GeneratorClipRef { sample, clip })
    }

    pub fn active_generator(&self) -> Option<&GeneratorCatalogEntry> {
        let list = &self.document.view.as_ref()?.generators;
        self.document
            .generators
            .selected_generator
            .as_ref()
            .and_then(|id| list.iter().find(|g| &g.handle == id))
            .or_else(|| list.first())
    }

    pub fn active_generator_action<'a>(
        &self,
        entry: &'a GeneratorCatalogEntry,
    ) -> Option<&'a GeneratorAction> {
        self.document
            .generators
            .selected_action
            .as_ref()
            .and_then(|id| entry.actions.iter().find(|a| &a.id == id))
            .or_else(|| entry.actions.first())
    }
}
