//! Choose a wavetable in the space normally used by its display. Keep the adjacent
//! controls fixed and never lay out all 29 previews below the fold.
use crate::{
    plugin::{
        appearance::Device,
        layout::model::{Control, Group},
        panel::window::PluginWindow,
    },
    ui::{icons::Icon, tokens::font},
};
use gpui::{prelude::*, *};

pub(super) const PAGE: usize = 9;

pub(super) fn owns(this: &PluginWindow, id: &str) -> bool {
    this.device == Device::Wave
        && matches!(
            id.split_once('.'),
            Some((
                "oscA" | "oscB" | "oscC",
                "bank" | "warpMode" | "wavetable" | "morphTo"
            ))
        )
}

pub(crate) fn view(
    this: &PluginWindow,
    group: &Group,
    cx: &mut Context<PluginWindow>,
) -> Option<Div> {
    let id = this.choice_open.as_deref()?;
    if !owns(this, id) {
        return None;
    }
    let control = group
        .controls
        .iter()
        .find(|control| matches!(control,Control::Choice{parameter,..} if parameter==id))?;
    let Control::Choice { options, .. } = control else {
        return None;
    };
    let parameter = this
        .details
        .as_ref()?
        .parameters
        .iter()
        .find(|p| !p.host && p.spec.id == id)?;
    let enabled = this.owner.upgrade().is_some_and(|owner| {
        let owner = owner.read(cx);
        owner.document_ready() && owner.plugin_configuration_target(&this.target).is_some()
    });
    let pages = options.len().div_ceil(PAGE).max(1);
    let current = this.choice_page.min(pages - 1);
    let options = &options[current * PAGE..((current + 1) * PAGE).min(options.len())];
    let t = this.oscillator_theme(id);
    let mut header = div().flex().items_center().px_2().gap_1().h(px(36.)).child(
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_color(rgb(t.accent))
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(font::SMALL))
            .child(control.label().unwrap_or(&parameter.spec.label).to_owned()),
    );
    if pages > 1 {
        header = header
            .child(
                t.icon_button("osc-previous", Icon::Left, "Previous wave banks")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.choice_page = (current + pages - 1) % pages;
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .text_color(rgb(t.muted))
                    .text_size(px(font::SMALL))
                    .child(format!("{} / {pages}", current + 1)),
            )
            .child(
                t.icon_button("osc-next", Icon::Right, "Next wave banks")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.choice_page = (current + 1) % pages;
                        cx.notify();
                    })),
            );
    }
    Some(
        div()
            .w_full()
            .h(px(this.oscillators().display()))
            .mb_2()
            .rounded_md()
            .border_1()
            .border_color(crate::app::preview::alpha(t.accent, 0.55))
            .bg(rgb(t.bg))
            .child(
                header.child(
                    t.icon_button("osc-close", Icon::Close, "Close choices")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.choice_open = None;
                            cx.notify();
                        })),
                ),
            )
            .child(super::choice::tiles(options, parameter, this, enabled, cx)),
    )
}
