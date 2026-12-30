//! Decide whether a single selector can share a module heading. Test all
//! options, so switching to a longer name never changes the layout.
use crate::{
    plugin::{
        details::PluginDetails,
        layout::model::{Control, Group},
    },
    ui::{theme::UI_FONT, tokens::font as sizes},
};
use gpui::{prelude::*, *};

pub(super) fn fits(group: &Group, details: &PluginDetails, width: f32, cx: &App) -> bool {
    let mut choices = group
        .controls
        .iter()
        .filter(|c| matches!(c, Control::Choice { .. }));
    let Some(choice) = choices.next() else {
        return false;
    };
    let selectors_only = group
        .controls
        .iter()
        .all(|c| matches!(c, Control::Choice { .. }));
    if (!selectors_only && choices.next().is_some()) || width < 232. {
        return false;
    }
    let heading = measure(&group.title, sizes::BODY, cx);
    // Two margins and the title gap.
    heading + 36. + required(choice, details, cx).max(146.) <= width
}

pub(super) fn required(control: &Control, details: &PluginDetails, cx: &App) -> f32 {
    let Control::Choice {
        parameter,
        options,
        label,
    } = control
    else {
        return f32::INFINITY;
    };
    let Some(p) = details
        .parameters
        .iter()
        .find(|p| !p.host && p.spec.id == *parameter)
    else {
        return f32::INFINITY;
    };
    let option = options
        .iter()
        .map(|o| measure(&o.label, sizes::SMALL, cx))
        .fold(0., f32::max);
    let label = measure(
        label.as_deref().unwrap_or(&p.spec.label),
        sizes::CAPTION,
        cx,
    );
    // Chevron, insets and option gaps.
    label + option + 50.
}

pub(super) fn measure(value: &str, size: f32, cx: &App) -> f32 {
    let text = cx.text_system();
    let face = text.resolve_font(&Font {
        weight: FontWeight::SEMIBOLD,
        ..font(UI_FONT)
    });
    value
        .chars()
        .map(|ch| {
            text.advance(face, px(size), ch)
                .map_or(0., |s| f32::from(s.width))
        })
        .sum::<f32>()
}

pub(super) fn heading(
    title: &str,
    height: f32,
    roomy: bool,
    band: Option<usize>,
    selector: Option<Div>,
    t: crate::ui::theme::Theme,
) -> Div {
    div()
        .h(px(height))
        .px_3()
        .flex()
        .items_center()
        .gap_2()
        .text_size(px(if roomy { sizes::BODY } else { sizes::SMALL }))
        .font_weight(FontWeight::SEMIBOLD)
        .when_some(band, |d, i| {
            d.child(
                div()
                    .text_color(rgb(t.track(i)))
                    .font(crate::ui::theme::numeric_font(FontWeight::BOLD))
                    .child(format!("{i:02}")),
            )
        })
        .child(title.to_owned())
        .children(selector)
}
