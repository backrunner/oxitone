//! Native editor actions are document requests; the UI never obtains a DSP control handle.
use crate::ui::tokens::font;
use crate::{
    plugin::panel::window::PluginWindow,
    vst3::model::{Command, LiveAction},
};
use gpui::{prelude::*, *};

pub fn view(this: &PluginWindow, cx: &mut Context<PluginWindow>) -> Div {
    let enabled = this.owner.upgrade().is_some_and(|owner| {
        let owner = owner.read(cx);
        owner.document_ready() && owner.plugin_configuration_target(&this.target).is_some()
    });
    let mut row = div().flex().flex_wrap().gap_2();
    for (id, label, action) in [
        (
            "vst3-instance-open",
            "Open native editor",
            Some(LiveAction::OpenEditor),
        ),
        (
            "vst3-instance-close",
            "Close native editor",
            Some(LiveAction::CloseEditor),
        ),
        ("vst3-instance-capture", "Apply state to code", None),
    ] {
        row = row.child(
            this.theme
                .ghost(id, label)
                .opacity(if enabled { 1. } else { 0.4 })
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !enabled {
                        return;
                    }
                    let target = this.target.clone();
                    let identity = this.identity.clone();
                    let _ = this.owner.update(cx, |owner, cx| {
                        if owner.document_ready()
                            && owner.project.as_ref().is_some_and(|p| {
                                crate::plugin::identity::key(p, &target) == identity
                            })
                        {
                            if let Some((site, usage)) = owner.plugin_configuration_target(&target)
                            {
                                let command = match action {
                                    Some(action) => Command::ControlInstance {
                                        site,
                                        usage,
                                        action,
                                    },
                                    None => Command::CaptureInstance { site, usage },
                                };
                                owner.document_request(
                                    crate::document::wire::DocumentOperation::Vst3 { command },
                                );
                            }
                        }
                        cx.notify();
                    });
                })),
        );
    }
    div().flex().flex_col().gap_2().child(row).child(
        div().text_size(px(font::SMALL)).text_color(rgb(this.theme.muted))
            .child("Native editor changes are temporary until applied to code. Apply captures parameters and preset state; save the project to keep them.")
    )
}
