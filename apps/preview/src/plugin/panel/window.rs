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
    Armed,
}

/// GPUI replay ranges refer to the preceding frame. Retaining a parent
/// skips its children, so a nested cache can point into a much older scene
/// after the mixer or another window moves underneath this panel.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RetainedLayer {
    Panel,
    Plot,
}

impl RetainedLayer {
    pub(crate) fn view<T: Render>(self, layer: Self, entity: Entity<T>) -> AnyElement {
        if self == layer {
            entity
                .cached(StyleRefinement::default().size_full())
                .into_any_element()
        } else {
            entity.into_any_element()
        }
    }
}

pub struct PluginWindow {
    pub(crate) retained: RetainedLayer,
    pub identity: String,
    pub target: DetailTarget,
    pub project: Arc<ViewProject>,
    pub details: Option<PluginDetails>,
    pub theme: Theme,
    pub(super) faceplate: std::cell::OnceCell<Theme>,
    pub(super) glass: std::cell::OnceCell<Theme>,
    pub(crate) editable: bool,
    pub device: crate::plugin::appearance::Device,
    pub tab: DetailTab,
    pub filter: ParameterFilter,
    pub(crate) find: Option<crate::plugin::parameters::search::Search>,
    pub(crate) list_scroll: UniformListScrollHandle,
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
    pub(crate) charts: crate::plugin::plot::surfaces::Charts,
    pub(crate) waves: crate::plugin::plot::wave_cache::Oscillators,
    pub plots: Arc<Vec<crate::plugin::plot::dispatch::Plot>>,
    pub parameter_bounds:
        std::rc::Rc<std::cell::RefCell<std::collections::HashMap<String, Bounds<Pixels>>>>,
    edit_stamp: u64,
    pub(super) projection: super::projection::Projection,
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
    pub(crate) sweep: Option<crate::plugin::plot::sweep::Sweep>,
    /// Pitches the owning channel is playing, one bit each.
    pub(crate) sounding: [u64; 2],
    pub(crate) reels: crate::plugin::plot::reel_motion::Reels,
    pub monitor: crate::plugin::plot::graph::monitor::Monitor,
    visualizer_frame: Option<(u64, bool)>,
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
        details: PluginDetails,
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
                || this.theme != owner.theme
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
            if this.theme != owner.theme {
                this.theme = owner.theme;
                this.invalidate_colors();
            }
            this.sync_status = status;
            if let Some(project) = &owner.project {
                if !Arc::ptr_eq(project, &this.project) {
                    this.refresh(project.clone());
                    this.invalidate_colors();
                    changed = true;
                    parameters_changed = true;
                }
            }
            if this.edit_stamp != owner.document.plugin.stamp {
                this.edit_stamp = owner.document.plugin.stamp;
                parameters_changed |= this.projection.active()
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
            let frame = owner
                .visualizers
                .tick(&this.identity)
                .map(|tick| (tick, owner.playback.playing));
            changed |= this.visualizer_frame != frame;
            this.visualizer_frame = frame;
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
        let list_scroll = UniformListScrollHandle::new();
        let scroll = list_scroll.0.borrow().base_handle.clone();
        let target = details.target.clone();
        let panel = resolve_panel(&project, Some(&details));
        let plots = Arc::new(crate::plugin::plot::dispatch::build(&details, &project));
        Self {
            identity: crate::plugin::identity::key(&project, &target),
            retained: RetainedLayer::Plot,
            device: Self::resolve_device(&project, Some(&details)),
            plots,
            charts: Default::default(),
            waves: Default::default(),
            parameter_bounds: Default::default(),
            edit_stamp: 0,
            projection: Default::default(),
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
            details: Some(details),
            target,
            project,
            theme,
            faceplate: Default::default(),
            glass: Default::default(),
            editable: false,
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
            visualizer_frame: None,
            visualizer_hover: None,
            visualizer_bounds: Default::default(),
            tab: DetailTab::Panel,
            filter: ParameterFilter::All,
            find: None,
            list_scroll,
            scroll,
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
        self.editable = false; // Hit targets still belong to the previous paint.
        self.projection = Default::default();
        self.waves = Default::default();
        self.charts = Default::default();
        self.details = crate::plugin::identity::follow(&project, &self.target, &self.identity)
            .and_then(|target| {
                self.target = target;
                details::resolve(&project, &self.target)
            });
        self.refresh_parameter_search();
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
}
