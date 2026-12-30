//! Choose the initial contents independently of the destination format.
use super::{home::COMMANDS, Action, Desktop};
use crate::{
    app::preview::Preview,
    ui::{
        controls::tip,
        theme::Theme,
        tokens::{font, radius},
    },
};
use gpui::{prelude::*, *};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Template {
    #[default]
    Starter,
    Empty,
}

impl Template {
    pub(super) fn command(self, action: Action) -> &'static str {
        match action {
            Action::Open => "open",
            Action::Demo => "demo",
            Action::New | Action::Folder if self == Self::Empty => "create-empty",
            Action::New | Action::Folder => "create",
        }
    }
}

impl Desktop {
    pub(super) fn select_template(&mut self, template: Template) {
        self.template = template;
        if !matches!(
            self.selection.and_then(|i| COMMANDS.get(i)),
            Some(Action::New | Action::Folder)
        ) {
            self.selection = Some(0);
        }
    }
}

pub(super) fn view(t: Theme, current: Template, cx: &Context<Preview>) -> Div {
    let mut choices = t.tool_group().bg(rgb(t.inset)).rounded(px(radius::LG));
    for (template, id, name, description) in [
        (
            Template::Starter,
            "new-starter",
            "Four notes",
            "A Keys track with one editable bar",
        ),
        (
            Template::Empty,
            "new-empty",
            "Empty",
            "Start with no tracks or patterns",
        ),
    ] {
        let selected = template == current;
        choices = choices.child(
            t.tool(id, name, selected)
                .w(px(98.))
                .h(px(26.))
                .text_size(px(font::BODY))
                .when(selected, |d| d.font_weight(FontWeight::SEMIBOLD))
                .tooltip(move |_, cx| tip(t, format!("{description} · ← / →"), cx))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(desktop) = &mut this.desktop {
                        desktop.select_template(template);
                        cx.notify();
                    }
                })),
        );
    }
    div()
        .flex()
        .items_center()
        .justify_between()
        .text_size(px(font::TITLE))
        .font_weight(FontWeight::SEMIBOLD)
        .child("Start with")
        .child(choices)
}
