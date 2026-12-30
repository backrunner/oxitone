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
    let pair = this.width < 574.;
    let mut row = div().w_full().flex().flex_wrap().gap_1().items_center();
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
                .when(pair, |d| d.w(relative(0.49)).bg(rgb(this.theme.button)))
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
    if this.recording.is_none() {
        row = row.child(
            this.theme
                .tool(
                    "vst3-record-expand",
                    "Record automation",
                    this.recording_selection.expanded,
                )
                .when(pair, |d| {
                    d.w(relative(0.49))
                        .when(!this.recording_selection.expanded, |d| {
                            d.bg(rgb(this.theme.button))
                        })
                })
                .relative()
                .child(super::input::marker(this, "record:toggle".into()))
                .on_click(cx.listener(|this, _, w, cx| {
                    this.recording_selection.expanded = !this.recording_selection.expanded;
                    if this.filter == crate::plugin::panel::window::ParameterFilter::Armed {
                        this.filter = crate::plugin::panel::window::ParameterFilter::All;
                        this.scroll.set_offset(Point::default());
                    }
                    this.focus(w, cx);
                    cx.notify();
                })),
        );
    }
    div().flex().flex_col().gap_1().child(row).child(
        div()
            .px_2()
            .text_size(px(font::SMALL))
            .text_color(rgb(this.theme.muted))
            .child("Apply to code and save to keep native editor changes."),
    )
}
