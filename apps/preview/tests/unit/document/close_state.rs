use crate::{
    document::close_state::CloseState,
    document::wire::{DocumentMessage, DocumentView},
};
use serde_json::json;

fn view() -> DocumentView {
    serde_json::from_value(json!({
        "projectRoot":"/project", "sessionId":"session", "revision":3, "acceptedRevision":3, "savedRevision":2,
        "status":"ready", "modified":true, "saving":false, "sites":[], "automationSites":[],
        "configurationSites":[], "rackSites":[], "files":[], "conflicts":[], "plugins":[]
    }))
    .unwrap()
}
fn response(request: &str, accepted: bool) -> DocumentMessage {
    serde_json::from_value(json!({
        "type":"response", "documentProtocolVersion":"2.0", "sessionId":"session",
        "requestId":request, "accepted":accepted, "revision":3,
        "error": if accepted { json!(null) } else { json!({"code":"SourceChanged","message":"Disk changed"}) }
    })).unwrap()
}
fn event(view: DocumentView) -> DocumentMessage {
    DocumentMessage::Event {
        document_protocol_version: "2.0".into(),
        view,
    }
}

#[test]
fn close_queued_while_typing_is_bound_to_the_code_ack_and_then_needs_a_separate_save() {
    let mut state = CloseState::default();
    state.open = true;
    let mut view = view();
    view.revision = 2;
    state.wait_for_code("code".into(), &view);
    state.observe(&response("another", true));
    assert!(!state.take_code_save(&view, true));
    state.observe(&response("code", true));
    assert!(!state.take_code_save(&view, true));
    view.revision = 3;
    assert!(state.take_code_save(&view, true));
    assert!(!state.take_code_save(&view, true));
    assert!(!state.complete(Some(&view), false));
}

#[test]
fn closing_follows_queued_typing_only_from_its_acknowledged_revision() {
    for intervening in [false, true] {
        let mut state = CloseState::default();
        state.open = true;
        let mut view = view();
        state.wait_for_code("older".into(), &view);
        state.observe(&response("older", true));
        if intervening {
            view.revision += 1;
        }
        state.follow_queued_code("last", &view);
        assert!(!state.take_code_save(&view, false));
        assert_eq!(state.saving(), !intervening);
        state.observe(&response("last", true));
        assert_eq!(state.take_code_save(&view, true), !intervening);
    }
}

#[test]
fn late_invalid_or_superseded_code_cannot_trigger_a_save_when_closing() {
    for reason in ["cancel", "restart", "invalid", "rejected", "changed"] {
        let mut state = CloseState::default();
        let mut view = view();
        state.open = true;
        state.wait_for_code("code".into(), &view);
        match reason {
            "cancel" => state.cancel(),
            "restart" => view.session_id = "new session".into(),
            "invalid" => view.status = "invalid".into(),
            "changed" => view.revision += 1,
            _ => {}
        }
        state.observe(&event(view.clone()));
        state.observe(&response("code", reason != "rejected"));
        assert!(!state.take_code_save(&view, reason != "invalid"));
        assert!(!state.saving());
        assert!(!state.complete(Some(&view), false));
        assert!(reason == "cancel" || state.error.is_some());
    }
}

#[test]
fn closing_waits_for_its_save_response_and_matching_clean_view_in_either_order() {
    for response_first in [false, true] {
        let mut state = CloseState::default();
        let mut view = view();
        state.begin_save("save".into(), &view);
        state.observe(&response("another", true));
        assert!(!state.complete(Some(&view), false));
        if response_first {
            state.observe(&response("save", true));
            assert!(!state.complete(Some(&view), false));
        }
        view.modified = false;
        view.saved_revision = 3;
        state.observe(&event(view.clone()));
        if !response_first {
            assert!(!state.complete(Some(&view), false));
            state.observe(&response("save", true));
        }
        assert!(!state.complete(Some(&view), true));
        assert!(state.complete(Some(&view), false));
    }
}

#[test]
fn rejected_or_cancelled_save_never_closes_and_late_ack_cannot_reactivate_it() {
    let mut state = CloseState::default();
    let mut view = view();
    state.begin_save("save".into(), &view);
    state.observe(&response("save", false));
    assert_eq!(state.error.as_deref(), Some("Disk changed"));
    assert!(!state.saving());
    state.begin_save("retry".into(), &view);
    state.cancel();
    state.observe(&response("retry", true));
    view.modified = false;
    view.saved_revision = 3;
    assert!(!state.complete(Some(&view), false));
}

#[test]
fn newer_edits_or_a_restarted_service_cancel_automatic_close() {
    for restart in [false, true] {
        let mut state = CloseState::default();
        let mut view = view();
        state.begin_save("save".into(), &view);
        if restart {
            view.session_id = "new-session".into();
        } else {
            view.revision = 4;
        }
        state.observe(&event(view.clone()));
        state.observe(&response("save", true));
        assert!(state.error.is_some());
        assert!(!state.saving());
        assert!(!state.complete(Some(&view), false));
    }
}
