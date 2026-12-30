//! Native recording controls submit semantic document requests only.
use super::vst3_arming as arming;
use crate::{plugin::panel::window::PluginWindow, vst3::model::Command, vst3::recording::Status};
use gpui::{prelude::*, *};

pub fn view(this: &PluginWindow, cx: &mut Context<PluginWindow>) -> Div {
    let theme = this.theme;
    let mut content = div().flex().flex_col().gap_2();
    if let Some(recording) = &this.recording {
        if recording.instance_id != this.identity {
            let id = recording.id.clone();
            return content
                .child(theme.label("Recording belongs to another instance"))
                .child(
                    theme
                        .ghost("vst3-record-other-cancel", "Cancel recording")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            submit(
                                this,
                                Command::CancelRecording {
                                    recording_id: id.clone(),
                                },
                                cx,
                            )
                        })),
                );
        }
        let status = match recording.status {
            Status::Starting => "Starting recording…",
            Status::Recording => "Recording · keep transport playing until Stop completes",
            Status::Stopping => "Stopping · waiting for audio boundary…",
            Status::Captured => "Take captured · acceptance failed",
            Status::Failed => "Recording failed",
        };
        content = content.child(theme.label(status));
        if let Some(error) = &recording.error {
            content = content.child(theme.label(error.message.clone()));
        }
        let id = recording.id.clone();
        let mut actions = div().flex().gap_2();
        if matches!(recording.status, Status::Recording | Status::Captured) {
            let stop_id = id.clone();
            actions = actions.child(
                theme
                    .ghost(
                        "vst3-record-stop",
                        if recording.status == Status::Captured {
                            "Retry acceptance"
                        } else {
                            "Stop recording"
                        },
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        submit(
                            this,
                            Command::StopRecording {
                                recording_id: stop_id.clone(),
                            },
                            cx,
                        )
                    })),
            );
        }
        return content.child(
            actions.child(
                theme
                    .ghost("vst3-record-cancel", "Cancel recording")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        submit(
                            this,
                            Command::CancelRecording {
                                recording_id: id.clone(),
                            },
                            cx,
                        )
                    })),
            ),
        );
    }
    let Some(details) = &this.details else {
        return content;
    };
    if !details
        .parameters
        .iter()
        .any(|p| arming::recordable(p).is_some())
    {
        return content.child(theme.label("No recordable parameters"));
    }
    let enabled = !this.recording_selection.parameters.is_empty()
        && this.owner.upgrade().is_some_and(|owner| {
            let owner = owner.read(cx);
            owner.document_ready() && owner.plugin_configuration_target(&this.target).is_some()
        });
    let controls = arming::modes(this, cx).child(
        theme
            .button("vst3-record-start", "Start recording")
            .px_2()
            .opacity(if enabled { 1. } else { 0.4 })
            .on_click(cx.listener(move |this, _, _, cx| {
                if !enabled {
                    return;
                }
                let target = this.target.clone();
                let identity = this.identity.clone();
                let mode = this.recording_selection.mode;
                let parameter_ids = this
                    .recording_selection
                    .parameters
                    .iter()
                    .copied()
                    .collect();
                let _ = this.owner.update(cx, |owner, cx| {
                    if owner.document_ready()
                        && owner
                            .project
                            .as_ref()
                            .is_some_and(|p| crate::plugin::identity::key(p, &target) == identity)
                    {
                        if let Some((site, usage)) = owner.plugin_configuration_target(&target) {
                            owner.document_request(
                                crate::document::wire::DocumentOperation::Vst3 {
                                    command: Command::StartRecording {
                                        site,
                                        usage,
                                        mode,
                                        parameter_ids,
                                    },
                                },
                            );
                        }
                    }
                    cx.notify();
                });
            })),
    );
    content
        .child(controls)
        .when(!this.arming_rows(), |d| d.child(arming::choices(this, cx)))
}
fn submit(this: &PluginWindow, command: Command, cx: &mut Context<PluginWindow>) {
    let _ = this.owner.update(cx, |owner, cx| {
        owner.document_request(crate::document::wire::DocumentOperation::Vst3 { command });
        cx.notify();
    });
}
