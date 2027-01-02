//! Reconcile document events and responses from the TypeScript service.
use crate::{app::preview::Preview, document::wire::DocumentMessage, engine::model::Diagnostic};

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
                    self.code
                        .disconnect(self.document.view.as_ref().is_some_and(|old| old.modified));
                    self.document.pending = None;
                    self.document.new_pattern = None;
                    self.document.copy_destination = None;
                    self.document.saved_copy = None;
                    self.document.plugin.clear_pending();
                    self.document.pending_notes = None;
                    self.document.playlist.pending = None;
                    self.document.playlist.bounce = None;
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
                    self.document.generators.picker = None;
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
                        message: error.display_message(&view.project_root),
                        path: None,
                    });
                }
                self.status = format!(
                    "{} · Source {} · Saved {}",
                    view.status, view.revision, view.saved_revision
                );
                self.observe_vst3_catalog(&view);
                // A native snapshot can beat its first document event. Anchor the initial
                // piano selection in the displayed source order once, never on later edits.
                if self.document.view.is_none() {
                    if let (Some(project), Some(order)) = (&self.project, &view.arrangement_order) {
                        if let Some(id) = project.first_in_order(&order.tracks) {
                            self.selected_clip = Some(id);
                            self.reconcile_pattern_selection();
                        }
                    }
                }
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
                    if let Some(path) = self.document.copy_destination.take() {
                        if accepted {
                            self.document.saved_copy = Some(path);
                        }
                    }
                    self.document.pending = None;
                    self.resolve_mix(accepted);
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
}
