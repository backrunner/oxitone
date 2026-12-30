//! Closing a document requires its own Save acknowledgement and the matching clean view.
use crate::document::wire::{DocumentMessage, DocumentView};

#[derive(Default)]
pub struct CloseState {
    pub open: bool,
    pub error: Option<String>,
    code: Option<CodeSubmission>,
    save: Option<Save>,
}
struct CodeSubmission {
    request: String,
    session: String,
    revision: Option<u64>,
}
struct Save {
    request: String,
    session: String,
    revision: u64,
    acknowledged: bool,
}
impl CloseState {
    pub fn saving(&self) -> bool {
        self.save.is_some() || self.code.is_some()
    }
    pub fn cancel(&mut self) {
        *self = Self::default();
    }
    pub fn wait_for_code(&mut self, request: String, view: &DocumentView) {
        self.error = None;
        self.code = Some(CodeSubmission {
            request,
            session: view.session_id.clone(),
            revision: None,
        });
    }

    /// A user can finish typing while a previous submission is still being checked.
    /// Follow that last flush only if it starts from the exact acknowledged revision.
    pub fn follow_queued_code(&mut self, request: &str, view: &DocumentView) {
        if self.open
            && self.code.as_ref().is_some_and(|code| {
                code.session == view.session_id
                    && code.revision == Some(view.revision)
                    && code.request != request
            })
        {
            self.wait_for_code(request.to_owned(), view);
        }
    }

    /// After the editor reconciles, Save may target only the acknowledged revision.
    pub fn take_code_save(&mut self, view: &DocumentView, ready: bool) -> bool {
        let Some(code) = &self.code else { return false };
        let Some(revision) = code.revision else {
            return false;
        };
        if view.session_id == code.session && view.revision < revision {
            return false;
        }
        let proceed =
            self.open && ready && view.session_id == code.session && view.revision == revision;
        self.code = None;
        if !proceed {
            self.error =
                Some("Review the latest draft and resolve any errors before saving.".into());
        }
        proceed
    }
    pub fn begin_save(&mut self, request: String, view: &DocumentView) {
        self.error = None;
        self.save = Some(Save {
            request,
            session: view.session_id.clone(),
            revision: view.revision,
            acknowledged: false,
        });
    }
    pub fn observe(&mut self, message: &DocumentMessage) {
        if let Some(code) = &mut self.code {
            match message {
                DocumentMessage::Response {
                    request_id,
                    session_id,
                    accepted,
                    revision,
                    error,
                    ..
                } if request_id == &code.request && session_id == &code.session => {
                    if *accepted {
                        code.revision = Some(*revision);
                    } else {
                        self.error = Some(error.as_ref().map_or_else(
                            || "The editor change was rejected.".into(),
                            |error| error.message.clone(),
                        ));
                        self.code = None;
                    }
                }
                DocumentMessage::Event { view, .. }
                    if view.session_id != code.session || view.status == "closed" =>
                {
                    self.error = Some("The document session changed before saving.".into());
                    self.code = None;
                }
                _ => {}
            }
        }
        let Some(save) = &mut self.save else { return };
        match message {
            DocumentMessage::Response {
                request_id,
                session_id,
                accepted,
                error,
                ..
            } if request_id == &save.request && session_id == &save.session => {
                if *accepted {
                    save.acknowledged = true;
                } else {
                    self.error = Some(error.as_ref().map_or_else(
                        || "Save failed. Your draft is still open.".into(),
                        |error| error.message.clone(),
                    ));
                    self.save = None;
                }
            }
            DocumentMessage::Event { view, .. }
                if view.session_id != save.session
                    || view.revision != save.revision
                    || view.status == "closed" =>
            {
                self.error = Some(
                    "The project changed while saving. Review the latest changes before closing."
                        .into(),
                );
                self.save = None;
            }
            _ => {}
        }
    }
    pub fn complete(&self, view: Option<&DocumentView>, pending: bool) -> bool {
        self.save.as_ref().zip(view).is_some_and(|(save, view)| {
            save.acknowledged
                && !pending
                && !view.modified
                && !view.saving
                && view.status == "ready"
                && view.session_id == save.session
                && view.revision == save.revision
                && view.saved_revision >= 0
                && view.saved_revision as u64 == save.revision
        })
    }
}
