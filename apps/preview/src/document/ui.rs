use crate::{
    app::preview::Preview, document::wire::*, engine::backend::Command, engine::model::Diagnostic,
};

#[derive(Default)]
pub struct DocumentUi {
    pub view: Option<DocumentView>,
    pub pending: Option<String>,
    pub(super) copy_destination: Option<std::path::PathBuf>,
    pub saved_copy: Option<std::path::PathBuf>,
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
    pub(super) new_pattern: Option<(u64, usize)>,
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
    pub fn presentation_active(&self) -> bool {
        self.project
            .as_ref()
            .is_some_and(|p| Some(p.snapshot.revision) == self.document.presentation_revision)
    }
    pub fn clear_presentation(&mut self) {
        self.document.new_pattern = None;
        self.document.playlist.pending_selection.clear();
        self.document.plugin.clear_pending();
        self.document.playlist.pending = None;
        self.document.playlist.bounce = None;
        self.document.pending_notes = None;
        self.document.pending_note_source.clear();
        self.document.pending_note_pattern = None;
        self.document.presentation_revision = None;
    }
    pub fn settle_presentation(&mut self) {
        if self.document_ready() && !self.presentation_active() {
            self.restore_playlist_selection();
            self.reveal_bounce();
            if let Some((revision, index)) = self.document.new_pattern.take() {
                let id = self
                    .document
                    .view
                    .as_ref()
                    .filter(|view| view.revision == revision)
                    .and_then(|view| view.arrangement_order.as_ref())
                    .filter(|order| order.patterns.len() == index + 1)
                    .map(|order| order.patterns[index].clone());
                if let Some(id) = id {
                    self.select_pattern(&id);
                }
            }
            if let Some(gesture) = self.document.pending_notes.take() {
                self.restore_note_selection(&gesture);
            }
            self.clear_presentation();
        }
    }
    pub fn source_ready(&self) -> bool {
        !self.code.dirty
            && self.document.pending.is_none()
            && self.document.view.as_ref().is_some_and(|view| {
                view.status == "ready"
                    && !view.saving
                    && view.accepted_revision == view.revision as i64
            })
    }
    pub fn document_ready(&self) -> bool {
        self.source_ready()
            && self
                .document
                .view
                .as_ref()
                .zip(self.project.as_ref())
                .is_some_and(|(view, project)| project.snapshot.revision == view.revision + 1)
    }
    pub fn active_diagnostic(&self) -> Option<&Diagnostic> {
        self.document.error.as_ref().or(self.diagnostic.as_ref())
    }
    pub fn pattern_site(&self) -> Option<&PatternSite> {
        let view = self.document.view.as_ref()?;
        let pattern_id = &self.piano_pattern()?.id;
        let Some(clip) = &self.selected_clip else {
            return view.sites.iter().find(|site| {
                site.pattern_id == *pattern_id && site.scope == "definition" && site.references == 0
            });
        };
        if self.document.edit_shared || self.composite_selected() {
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
                        && site.placements.as_slice() == std::slice::from_ref(clip)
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
            DocumentOperation::Save | DocumentOperation::SaveCopy { .. } => self.source_ready(),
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
        let new_pattern = match &operation {
            DocumentOperation::Project {
                edit: super::project_edit::ProjectEdit::CreatePattern { .. },
            } => view
                .arrangement_order
                .as_ref()
                .map(|order| (view.revision + 1, order.patterns.len())),
            _ => None,
        };
        let copy_destination = match &operation {
            DocumentOperation::SaveCopy { path } => Some(std::path::PathBuf::from(path)),
            _ => None,
        };
        let request = DocumentRequest {
            document_protocol_version: "2.0".into(),
            session_id: view.session_id.clone(),
            request_id: request_id.clone(),
            base_revision: view.revision,
            operation,
        };
        if self.send_document(request) {
            self.document.new_pattern = new_pattern;
            self.document.copy_destination = copy_destination;
            self.document.saved_copy = None;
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
