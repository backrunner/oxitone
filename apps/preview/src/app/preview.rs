use crate::{
    engine::analysis::AnalysisMap,
    engine::backend::{Backend, Command},
    engine::model::{Diagnostic, PlaybackStatus, UiEvent, ViewProject},
    engine::wire::Frame,
    ui::theme::Theme,
};
use gpui::{prelude::*, *};
use std::{sync::Arc, time::Duration};

pub struct Preview {
    pub(crate) backend: Backend,
    pub(crate) desktop: Option<crate::desktop::Desktop>,
    pub document: crate::document::ui::DocumentUi,
    pub theme: Theme,
    pub project: Option<Arc<ViewProject>>,
    pub playback: PlaybackStatus,
    pub cue_frame: u64,
    pub requested_playing: Option<bool>,
    pub requested_position: Option<(u64, u64)>,
    pub show_shortcuts: bool,
    pub palette: crate::app::palette::Palette,
    pub view_menu: crate::app::view_menu::ViewMenu,
    pub pattern_picker: crate::pattern::navigation::PatternPicker,
    pub metronome: bool,
    pub metronome_pending: Option<bool>,
    pub show_about: bool,
    pub workflow_bounds: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
    pub transport_bounds: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
    pub status_details: bool,
    pub diagnostic_expanded: bool,
    pub close: crate::document::close_state::CloseState,
    pub analysis: AnalysisMap,
    pub analysis_updated: std::time::Instant,
    pub selected_clip: Option<String>,
    pub selected_scope: String,
    pub zoom: f32,
    pub piano: crate::piano::layout::PianoState,
    pub workspace: crate::workspace::state::Workspace,
    pub loop_enabled: bool,
    pub loop_start: f64,
    pub loop_end: f64,
    pub status: String,
    pub diagnostic: Option<Diagnostic>,
    pub show_scopes: bool,
    pub piano_focus: FocusHandle,
    pub mixer_focus: FocusHandle,
    pub inspector_focus: FocusHandle,
    pub workspace_focus: FocusHandle,
    pub code: crate::document::code::editor::CodeEditor,
    pub plugin_windows:
        std::collections::HashMap<String, Entity<crate::plugin::panel::window::PluginWindow>>,
    pub visualizers: crate::visualizer::VisualizerStore,
}

impl Preview {
    pub fn new(
        backend: Backend,
        desktop: Option<crate::desktop::Desktop>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let owner = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            owner
                .update(cx, |this, cx| this.request_close(window, cx))
                .unwrap_or(true)
        });
        let workspace_focus = cx.focus_handle();
        workspace_focus.focus(window, cx);
        crate::capture::runner::schedule(window, cx);
        crate::document::code::theme::apply(Theme::from_appearance(window.appearance()), cx);
        cx.observe_window_appearance(window, |this, window, cx| {
            this.theme = Theme::from_appearance(window.appearance());
            crate::document::code::theme::apply(this.theme, cx);
            cx.notify();
        })
        .detach();
        cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(33))
                .await;
            let Ok(Ok(())) = cx.update(|window, cx| {
                this.update(cx, |view, cx| {
                    view.poll(window, cx);
                    cx.notify();
                })
            }) else {
                break;
            };
        })
        .detach();
        Self {
            backend,
            desktop,
            document: Default::default(),
            theme: Theme::from_appearance(window.appearance()),
            project: None,
            playback: PlaybackStatus::default(),
            cue_frame: 0,
            requested_playing: None,
            requested_position: None,
            show_shortcuts: false,
            palette: Default::default(),
            view_menu: Default::default(),
            pattern_picker: Default::default(),
            metronome: false,
            metronome_pending: None,
            show_about: false,
            workflow_bounds: Default::default(),
            transport_bounds: Default::default(),
            status_details: false,
            diagnostic_expanded: false,
            close: Default::default(),
            analysis: AnalysisMap::new(),
            analysis_updated: std::time::Instant::now(),
            selected_clip: None,
            selected_scope: "mix_master".into(),
            zoom: 17.0,
            piano: crate::piano::layout::PianoState::default(),
            workspace: crate::workspace::state::Workspace {
                piano_fraction: crate::workspace::layout::initial_split(f32::from(
                    window.viewport_size().width - px(2. * crate::ui::island::GUTTER),
                )),
                ..Default::default()
            },
            loop_enabled: false,
            loop_start: 0.0,
            loop_end: 16.0,
            status: "Waiting for code".into(),
            diagnostic: None,
            show_scopes: false,
            piano_focus: cx.focus_handle(),
            mixer_focus: cx.focus_handle(),
            inspector_focus: cx.focus_handle(),
            workspace_focus,
            code: Default::default(),
            plugin_windows: Default::default(),
            visualizers: Default::default(),
        }
    }

    fn poll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.scroll_chain_drag();
        let mut document_changed = false;
        while let Ok(event) = self.backend.events.try_recv() {
            match event {
                UiEvent::Metronome(enabled) => {
                    self.metronome = enabled;
                    self.metronome_pending = None;
                }
                UiEvent::Document(message) => {
                    document_changed = true;
                    self.observe_document(message);
                }
                UiEvent::Accepted(project) => {
                    // A queued creation also needs the matching native snapshot, which
                    // can arrive in a later poll than the document acknowledgement.
                    document_changed |= self.code_commands_pending();
                    if self.project.is_none() {
                        self.loop_end = project.plan.content_end_beat.to_f64().max(4.0);
                        self.workspace.dock_open = true;
                        self.workspace.dock = crate::workspace::layout::DockMode::Split;
                        if let Some(order) = self
                            .document
                            .view
                            .as_ref()
                            .and_then(|v| v.arrangement_order.as_ref())
                        {
                            self.selected_clip = project.first_in_order(&order.tracks);
                        }
                    }
                    if self.selected_scope != "mix_master"
                        && !project
                            .telemetry
                            .channels
                            .iter()
                            .chain(&project.telemetry.buses)
                            .any(|node| node.id == self.selected_scope)
                    {
                        self.selected_scope = "mix_master".into();
                        self.workspace.chain.reset_owner();
                    }
                    if !self.project.as_ref().is_some_and(|old| {
                        std::sync::Arc::ptr_eq(&old.telemetry, &project.telemetry)
                    }) {
                        let telemetry = &project.telemetry;
                        self.analysis.clear();
                        for node in telemetry.channels.iter().chain(&telemetry.buses) {
                            self.analysis.insert(node.id.clone(), Default::default());
                        }
                        self.visualizers
                            .attach(&telemetry.inserts, project.snapshot.sample_rate);
                    }
                    self.reconcile_chain(&project);
                    if let Some(previous) = self.project.replace(project) {
                        self.retime_loop(&previous);
                    }
                    self.reconcile_pattern_selection();
                    self.reveal_new_automation();
                    self.reveal_tempo_automation();
                    self.settle_presentation();
                    self.diagnostic = None;
                    self.status = "Code up to date".into();
                }
                UiEvent::Diagnostic(diagnostic) => {
                    self.requested_playing = None;
                    self.requested_position = None;
                    self.diagnostic = Some(diagnostic);
                }
                UiEvent::Status(status) => {
                    if status == "watching"
                        && self
                            .diagnostic
                            .as_ref()
                            .is_some_and(|d| d.code == "PreviewBuildFailed")
                    {
                        self.diagnostic = None;
                    }
                    self.status = if status == "building" {
                        "Building code"
                    } else {
                        "Code up to date"
                    }
                    .into();
                }
                UiEvent::Playback(status) => self.observe_transport(status),
                UiEvent::Shutdown => cx.quit(),
            }
        }
        self.poll_desktop();
        // A minimized or occluded window may not paint again. Process the whole
        // document batch before following an acknowledgement with the queued Save.
        if document_changed {
            self.sync_code(window, cx);
        }
        if self.close.complete(
            self.document.view.as_ref(),
            self.document.pending.is_some() || self.code.dirty || self.code_commands_pending(),
        ) {
            self.close.cancel();
            cx.quit();
            return;
        }
        if let Some(project) = &self.project {
            let epoch = project
                .telemetry
                .epoch
                .load(std::sync::atomic::Ordering::Relaxed);
            for node in project
                .telemetry
                .channels
                .iter()
                .chain(project.telemetry.buses.iter())
            {
                if let Some(analysis) = self.analysis.get_mut(&node.id) {
                    analysis.update(node, self.playback.audible, epoch, self.playback.playing);
                }
            }
            self.visualizers.update(
                &project.snapshot,
                &project.telemetry.inserts,
                epoch,
                self.playback.playing,
            );
            self.analysis_updated = std::time::Instant::now();
        }
    }

    pub fn transport(&self, command: serde_json::Value) {
        let _ = self
            .backend
            .commands
            .send(Command::Frame(Frame::Transport { command }, None));
    }
}

pub fn alpha(value: u32, alpha: f32) -> Rgba {
    Rgba {
        a: alpha,
        ..rgb(value)
    }
}
