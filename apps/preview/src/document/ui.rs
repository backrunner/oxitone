use crate::{
    app::preview::Preview, document::wire::*, engine::backend::Command, engine::model::Diagnostic,
};

#[derive(Default)]
pub struct DocumentUi {
    pub view: Option<DocumentView>,
    pub pending: Option<String>,
    pub error: Option<Diagnostic>,
    pub notes: crate::piano::notes::selection::NoteSelection,
    pub gesture: Option<crate::piano::notes::edit::NoteGesture>,
    pub pending_notes: Option<crate::piano::notes::edit::NoteGesture>,
    pub pending_note_source: Vec<SourceNote>,
    pub pending_note_pattern: Option<String>,
    pub presentation_revision: Option<u64>,
    pub show_code: bool,
    pub patterns_open: bool,
    pub browser_open: bool,
    pub browser: crate::browser::tree::BrowserTree,
    pub patterns_selected: Option<String>,
    pub playlist: crate::playlist::edit::PlaylistUi,
    pub mixer: crate::mixer::edit::MixerUi,
    pub tempo: crate::transport::tempo_edit::TempoUi,
    pub export: crate::export::state::ExportUi,
    pub edit_shared: bool,
    pub manager: crate::plugin::library::manager::ManagerUi,
    pub generators: crate::generator::state::GeneratorUi,
    pub configuration: crate::document::configuration::edit::ConfigurationUi,
    pub plugin: crate::plugin::edit::PluginEdit,
    pub automation: crate::automation::edit::AutomationUi,
    pub windows: crate::workspace::windows::manager::WindowManager,
    serial: u64,
}
impl Preview {
    pub fn observe_document(&mut self, message: DocumentMessage) {
        self.close.observe(&message);
        match message {
            DocumentMessage::Event { view, .. } => {
                let changed = self.document.view.as_ref().is_none_or(|old| {
                    old.session_id != view.session_id || old.revision != view.revision
                });
                if self
                    .document
                    .view
                    .as_ref()
                    .is_some_and(|old| old.session_id != view.session_id)
                {
                    self.document.pending = None;
                    self.document.plugin.clear_pending();
                    self.document.pending_notes = None;
                    self.document.playlist.pending = None;
                    self.document.pending_note_source.clear();
                    self.document.presentation_revision = None;
                    self.document.mixer.pending = None;
                    self.workspace.chain.reset_owner();
                    self.document.manager.assignment_pending = false;
                    self.document.automation.pending = None;
                    self.document.manager.vst3 = Default::default();
                    self.document.generators.active_input = None;
                    self.document.generators.add_mcp_pending = None;
                    self.document.generators.error = None;
                }
                if changed {
                    self.document.playlist.brush = None;
                    self.document.browser.drag = None;
                    self.cancel_plugin_gesture();
                    self.document.error = None;
                    self.document.playlist.drag = None;
                    self.cancel_mix_gesture();
                    self.document.mixer.insert.reset();
                    self.document.tempo.input = None;
                    self.document.notes.clear();
                    self.document.gesture = None;
                    self.document.automation.gesture = None;
                    self.document.configuration.input = None;
                }
                if let Some(error) = &view.diagnostic {
                    self.document.error = Some(Diagnostic {
                        code: error.code.clone(),
                        message: error.message.clone(),
                        path: None,
                    });
                }
                self.status = format!(
                    "{} · Source {} · Saved {}",
                    view.status, view.revision, view.saved_revision
                );
                self.observe_vst3_catalog(&view);
                self.document.view = Some(view);
            }
            DocumentMessage::Response {
                request_id,
                session_id,
                accepted,
                error,
                revision,
                ..
            } => {
                if self
                    .document
                    .view
                    .as_ref()
                    .is_some_and(|view| view.session_id == session_id)
                    && self.document.pending.as_deref() == Some(&request_id)
                {
                    self.observe_code_response(&request_id, accepted);
                    self.document.pending = None;
                    self.document.mixer.pending = None;
                    if !accepted {
                        self.document.mixer.insert.reveal = None;
                    }
                    if self.document.manager.assignment_pending {
                        self.document.manager.assignment_pending = false;
                        if accepted {
                            self.document.manager.assignment = None;
                            self.document.manager.open = false;
                            self.document
                                .windows
                                .forget(crate::workspace::windows::manager::WindowId::Plugins);
                        }
                    }
                    if !accepted || self.document.presentation_revision == Some(revision + 1) {
                        self.clear_presentation();
                    }
                    if let Some(handle) = self.document.generators.add_mcp_pending.take() {
                        if accepted {
                            self.document.generators.adding_mcp = false;
                            self.document.generators.selected_generator = Some(handle);
                            self.document.generators.error = None;
                        }
                    }
                    self.document.automation.pending = None;
                    if accepted {
                        self.status = format!("Source {revision} accepted");
                    }
                    if !accepted {
                        if let Some(error) = error {
                            if self.document.generators.open {
                                self.document.generators.error = Some(error.message.clone());
                            }
                            self.document.error = Some(Diagnostic {
                                code: error.code,
                                message: error.message,
                                path: None,
                            });
                        }
                    }
                }
            }
        }
        self.settle_presentation();
    }
    pub fn presentation_active(&self) -> bool {
        self.project
            .as_ref()
            .is_some_and(|p| Some(p.snapshot.revision) == self.document.presentation_revision)
    }
    pub fn clear_presentation(&mut self) {
        self.document.playlist.pending_selection.clear();
        self.document.plugin.clear_pending();
        self.document.playlist.pending = None;
        self.document.pending_notes = None;
        self.document.pending_note_source.clear();
        self.document.pending_note_pattern = None;
        self.document.presentation_revision = None;
    }
    pub fn settle_presentation(&mut self) {
        if self.document_ready() && !self.presentation_active() {
            self.restore_playlist_selection();
            if let Some(gesture) = self.document.pending_notes.take() {
                self.restore_note_selection(&gesture);
            }
            self.clear_presentation();
        }
    }
    pub fn document_ready(&self) -> bool {
        self.document.pending.is_none()
            && self.document.view.as_ref().is_some_and(|view| {
                view.status == "ready"
                    && !view.saving
                    && view.accepted_revision == view.revision as i64
                    && self
                        .project
                        .as_ref()
                        .is_some_and(|project| project.snapshot.revision == view.revision + 1)
            })
    }
    pub fn active_diagnostic(&self) -> Option<&Diagnostic> {
        self.document.error.as_ref().or(self.diagnostic.as_ref())
    }
    pub fn pattern_site(&self) -> Option<&PatternSite> {
        let project = self.project.as_ref()?;
        let clip = project
            .snapshot
            .pattern_clips
            .iter()
            .find(|clip| Some(&clip.id) == self.selected_clip.as_ref())?;
        let view = self.document.view.as_ref()?;
        let pattern_id = &self.piano_pattern()?.id;
        if self.document.edit_shared || pattern_id != &clip.pattern_id {
            view.sites
                .iter()
                .find(|site| &site.pattern_id == pattern_id && site.scope == "definition")
                .or_else(|| {
                    view.sites
                        .iter()
                        .find(|site| &site.pattern_id == pattern_id && site.references == 1)
                })
        } else {
            view.sites
                .iter()
                .find(|site| {
                    &site.pattern_id == pattern_id
                        && site.scope == "reference"
                        && site.placements == [clip.id.clone()]
                })
                .or_else(|| {
                    view.sites
                        .iter()
                        .find(|site| &site.pattern_id == pattern_id && site.references == 1)
                })
        }
    }
    pub fn edit_placement(&self) -> Option<String> {
        if !self.composite_selected()
            && !self.document.edit_shared
            && self
                .pattern_site()
                .is_some_and(|site| site.scope == "reference")
        {
            self.selected_clip.clone()
        } else {
            None
        }
    }
    pub fn document_operation_ready(&self, operation: &DocumentOperation) -> bool {
        match operation {
            DocumentOperation::Vst3 {
                command: crate::vst3::model::Command::CancelRecording { recording_id },
            } => self.document.view.as_ref().is_some_and(|view| {
                view.status != "closed"
                    && view
                        .vst3_recording
                        .as_ref()
                        .is_some_and(|r| r.id == *recording_id)
            }),
            DocumentOperation::Vst3 {
                command: crate::vst3::model::Command::AttachRender { .. },
            } => self.document_ready(),
            DocumentOperation::Generator {
                command: crate::generator::wire::GeneratorCommand::Cancel { .. },
            } => self
                .document
                .view
                .as_ref()
                .is_some_and(|view| view.status != "closed"),
            DocumentOperation::Generator {
                command:
                    crate::generator::wire::GeneratorCommand::Run { .. }
                    | crate::generator::wire::GeneratorCommand::Commit { .. },
            } => self.document_ready(),
            DocumentOperation::Generator { .. }
            | DocumentOperation::RefreshPlugins
            | DocumentOperation::Vst3 { .. }
            | DocumentOperation::VerifyPlugin { .. }
            | DocumentOperation::InstallPlugin { .. }
            | DocumentOperation::UpgradePlugin { .. }
            | DocumentOperation::UninstallPlugin { .. }
            | DocumentOperation::RepairPlugin { .. }
            | DocumentOperation::Code { .. }
            | DocumentOperation::CreateFile { .. }
            | DocumentOperation::Undo
            | DocumentOperation::Redo
            | DocumentOperation::ResolveConflict { .. }
            | DocumentOperation::CancelMaterialize { .. } => {
                self.document.pending.is_none()
                    && self.document.view.as_ref().is_some_and(|view| {
                        !view.saving && view.status != "closed" && view.status != "building"
                    })
            }
            _ => self.document_ready(),
        }
    }
    pub fn document_request(&mut self, operation: DocumentOperation) {
        if !self.document_operation_ready(&operation) {
            return;
        }
        let Some(view) = &self.document.view else {
            return;
        };
        self.document.serial += 1;
        let request_id = format!("stream/gpui-{}/{}", view.session_id, self.document.serial);
        let request = DocumentRequest {
            document_protocol_version: "2.0".into(),
            session_id: view.session_id.clone(),
            request_id: request_id.clone(),
            base_revision: view.revision,
            operation,
        };
        if self.send_document(request) {
            self.document.error = None;
            self.document.pending = Some(request_id);
            self.document.presentation_revision =
                self.project.as_ref().map(|p| p.snapshot.revision);
        }
    }
    pub fn send_document(&self, request: DocumentRequest) -> bool {
        self.backend
            .commands
            .send(Command::Document(request))
            .is_ok()
    }
    pub fn cancel_vst3(&mut self) {
        let Some(view) = &self.document.view else {
            return;
        };
        self.document.serial += 1;
        self.send_document(DocumentRequest {
            document_protocol_version: "2.0".into(),
            session_id: view.session_id.clone(),
            request_id: format!("stream/gpui-{}/{}", view.session_id, self.document.serial),
            base_revision: view.revision,
            operation: DocumentOperation::Vst3 {
                command: crate::vst3::model::Command::Cancel,
            },
        });
    }
    pub fn cancel_generator_job(&mut self, job_id: String) {
        let Some(view) = &self.document.view else {
            return;
        };
        self.document.serial += 1;
        self.send_document(DocumentRequest {
            document_protocol_version: "2.0".into(),
            session_id: view.session_id.clone(),
            request_id: format!("stream/gpui-{}/{}", view.session_id, self.document.serial),
            base_revision: view.revision,
            operation: DocumentOperation::Generator {
                command: crate::generator::wire::GeneratorCommand::Cancel { job_id },
            },
        });
    }
}
