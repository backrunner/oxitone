//! Detail windows observe accepted snapshots, and never own an audio backend.
use super::resolve::{resolve_panel, sync_status};
use crate::{
    app::preview::Preview,
    engine::model::ViewProject,
    plugin::details::{self, DetailTarget, PluginDetails},
    ui::theme::Theme,
};
use gpui::{prelude::*, *};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DetailTab {
    Panel,
    Parameters,
    Resources,
    Plugin,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ParameterFilter {
    All,
    Source,
    Automated,
}

pub struct PluginWindow {
    pub identity: String,
    pub target: DetailTarget,
    pub project: Arc<ViewProject>,
    pub details: Option<PluginDetails>,
    pub theme: Theme,
    pub device: crate::plugin::appearance::Device,
    pub tab: DetailTab,
    pub filter: ParameterFilter,
    pub scroll: ScrollHandle,
    pub scroll_drag: Option<(f32, f32, f32)>,
    pub copied: bool,
    pub parameter_specs: bool,
    pub recording_selection: crate::vst3::recording::Selection,
    pub recording: Option<crate::vst3::recording::Recording>,
    pub panel: Option<Arc<crate::plugin::layout::model::Layout>>,
    pub page: String,
    pub stacked_waveforms: bool,
    pub choice_open: Option<String>,
    pub choice_origin: Point<Pixels>,
    pub choice_page: usize,
    pub compact_plot: usize,
    pub(crate) section: usize,
    pub resource_picker: Option<String>,
    pub sample_anchor: usize,
    pub graph_selected: Option<String>,
    pub expanded_groups: std::collections::HashSet<String>,
    pub plots: Arc<Vec<crate::plugin::plot::dispatch::Plot>>,
    pub parameter_bounds:
        std::rc::Rc<std::cell::RefCell<std::collections::HashMap<String, Bounds<Pixels>>>>,
    edit_stamp: u64,
    projected: bool,
    source_ready: bool,
    pub sync_status: String,
    pub(crate) owner: WeakEntity<Preview>,
    pub width: f32,
    pub height: f32,
    pub request_focus: bool,
    pub source_button: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
    pub sample_slots:
        std::rc::Rc<std::cell::RefCell<std::collections::HashMap<String, Bounds<Pixels>>>>,
    pub(crate) levels: super::levels::Levels,
    /// Nominal phase of a modulation effect while the transport runs.
    pub(crate) sweep: Option<f32>,
    /// Pitches the owning channel is playing, one bit each.
    pub(crate) sounding: [u64; 2],
    pub(crate) reels: crate::plugin::plot::reel_motion::Reels,
    pub monitor: crate::plugin::plot::graph::monitor::Monitor,
    pub visualizer_tick: u64,
    pub visualizer_hover: Option<(f32, f32)>,
    pub visualizer_bounds: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
    pub(crate) focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl PluginWindow {
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }
    pub(crate) fn new(
        target: DetailTarget,
        project: Arc<ViewProject>,
        owner: Entity<Preview>,
        status: String,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Self {
        let project_changes = cx.observe(&owner, |this, owner, cx| {
            let owner = owner.read(cx);
            let status = sync_status(owner);
            let mut changed = status != this.sync_status
                || this.theme.bg != owner.theme.bg
                || this.source_ready != owner.document_ready();
            this.source_ready = owner.document_ready();
            let recording = owner
                .document
                .view
                .as_ref()
                .and_then(|v| v.vst3_recording.clone());
            changed |= this.recording != recording;
            this.recording = recording;
            let mut parameters_changed = false;
            this.theme = owner.theme;
            this.sync_status = status;
            if let Some(project) = &owner.project {
                if !Arc::ptr_eq(project, &this.project) {
                    this.refresh(project.clone());
                    this.theme = owner.theme;
                    changed = true;
                    parameters_changed = true;
                }
            }
            if this.edit_stamp != owner.document.plugin.stamp {
                this.edit_stamp = owner.document.plugin.stamp;
                parameters_changed |= this.projected
                    || owner
                        .document
                        .plugin
                        .changes()
                        .iter()
                        .any(|c| c.identity == this.identity);
            }
            if parameters_changed {
                this.project_edit(owner);
            }
            if this
                .details
                .as_ref()
                .is_some_and(|d| crate::visualizer::is_visualizer(&d.info.descriptor.plugin_id))
                && this.visualizer_tick != owner.visualizers.tick
            {
                this.visualizer_tick = owner.visualizers.tick;
                changed = true;
            }
            changed |= this.observe_output(owner);
            changed |= this.observe_reels(owner, cx);
            changed |= this.observe_levels(owner);
            changed |= this.observe_sweep(owner, cx);
            changed |= this.observe_notes(owner);
            if changed || parameters_changed {
                cx.notify();
            }
        });
        let focus = cx.focus_handle();
        let details = details::resolve(&project, &target);
        let panel = resolve_panel(&project, details.as_ref());
        let plots = Arc::new(details.as_ref().map_or_else(Vec::new, |d| {
            crate::plugin::plot::dispatch::build(d, &project)
        }));
        Self {
            identity: crate::plugin::identity::key(&project, &target),
            device: Self::resolve_device(&project, details.as_ref()),
            plots,
            parameter_bounds: Default::default(),
            edit_stamp: 0,
            projected: false,
            source_ready: false,
            stacked_waveforms: true,
            choice_open: None,
            choice_origin: Point::default(),
            choice_page: 0,
            compact_plot: 0,
            section: 0,
            resource_picker: None,
            sample_anchor: 0,
            graph_selected: None,
            expanded_groups: Default::default(),
            page: panel
                .as_ref()
                .and_then(|p| p.pages.first())
                .map_or_else(String::new, |p| p.id.clone()),
            panel,
            sync_status: status,
            details,
            target,
            project,
            theme,
            width: 820.,
            height: 640.,
            request_focus: true,
            source_button: Default::default(),
            sample_slots: Default::default(),
            levels: Default::default(),
            sweep: None,
            sounding: [0; 2],
            reels: Default::default(),
            monitor: Default::default(),
            visualizer_tick: 0,
            visualizer_hover: None,
            visualizer_bounds: Default::default(),
            tab: DetailTab::Panel,
            filter: ParameterFilter::All,
            scroll: ScrollHandle::new(),
            scroll_drag: None,
            copied: false,
            parameter_specs: false,
            recording_selection: Default::default(),
            recording: None,
            owner: owner.downgrade(),
            focus,
            _subscriptions: vec![project_changes],
        }
    }
    fn refresh(&mut self, project: Arc<ViewProject>) {
        self.details = crate::plugin::identity::follow(&project, &self.target, &self.identity)
            .and_then(|target| {
                self.target = target;
                details::resolve(&project, &self.target)
            });
        let panel = resolve_panel(&project, self.details.as_ref());
        let same_identity = self
            .panel
            .as_ref()
            .zip(panel.as_ref())
            .is_some_and(|(old, new)| {
                old.plugin_id == new.plugin_id && old.plugin_version == new.plugin_version
            });
        if !same_identity
            || !panel
                .as_ref()
                .is_some_and(|p| p.pages.iter().any(|p| p.id == self.page))
        {
            self.choice_open = None;
            self.resource_picker = None;
            self.sample_anchor = 0;
            self.graph_selected = None;
            self.compact_plot = 0;
            self.section = 0;
            self.visualizer_hover = None;
            self.expanded_groups.clear();
            self.page = panel
                .as_ref()
                .and_then(|p| p.pages.first())
                .map_or_else(String::new, |p| p.id.clone());
            self.scroll.set_offset(point(px(0.), px(0.)));
        }
        self.device = Self::resolve_device(&project, self.details.as_ref());
        self.panel = panel;
        self.recording_selection.parameters.retain(|id| {
            self.details.as_ref().is_some_and(|details| {
                details.parameters.iter().any(|p| {
                    !p.host
                        && p.spec.automation == Some(true)
                        && p.spec.id.parse::<u32>() == Ok(*id)
                })
            })
        });
        self.project = project;
        self.copied = false;
    }
    fn project_edit(&mut self, owner: &Preview) {
        self.projected = false;
        self.details = crate::plugin::identity::follow(&self.project, &self.target, &self.identity)
            .and_then(|target| details::resolve(&self.project, &target));
        if let Some(details) = &mut self.details {
            let axis = if owner.document.plugin.gesture.is_some() {
                crate::plugin::plot::instruments::sample::axis(details)
            } else {
                None
            };
            for change in owner
                .document
                .plugin
                .changes()
                .iter()
                .filter(|c| c.identity == self.identity)
                .filter(|_| owner.document.plugin.gesture.is_some() || owner.presentation_active())
            {
                if let Some(parameter) = details
                    .parameters
                    .iter_mut()
                    .find(|p| p.host == change.host && p.spec.id == change.parameter)
                {
                    parameter.value = change.value;
                    parameter.explicit = true;
                    self.projected = true;
                }
            }
            self.plots = Arc::new(crate::plugin::plot::dispatch::projected(
                details,
                &self.project,
                axis,
            ));
        } else {
            self.plots = Arc::new(vec![]);
        }
    }
}
