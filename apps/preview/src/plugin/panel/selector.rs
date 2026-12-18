//! Decide whether a single selector can share a module heading. Test all
//! options, so switching to a longer name never changes the layout.
use crate::{
    plugin::{
        details::PluginDetails,
        layout::model::{Control, Group},
    },
    ui::{theme::UI_FONT, tokens::font as sizes},
};
use gpui::*;

pub(super) fn fits(group: &Group, details: &PluginDetails, width: f32, cx: &App) -> bool {
    let mut choices = group
        .controls
        .iter()
        .filter(|c| matches!(c, Control::Choice { .. }));
    let Some(Control::Choice {
        parameter,
        options,
        label,
    }) = choices.next()
    else {
        return false;
    };
    if choices.next().is_some() || width < 232. {
        return false;
    }
    let Some(p) = details
        .parameters
        .iter()
        .find(|p| !p.host && p.spec.id == *parameter)
    else {
        return false;
    };
    let text = cx.text_system();
    let face = text.resolve_font(&Font {
        weight: FontWeight::SEMIBOLD,
        ..font(UI_FONT)
    });
    let measure = |value: &str, size: f32| {
        value
            .chars()
            .map(|ch| {
                text.advance(face, px(size), ch)
                    .map_or(0., |s| f32::from(s.width))
            })
            .sum::<f32>()
    };
    let option = options
        .iter()
        .map(|o| measure(&o.label, sizes::SMALL))
        .fold(0., f32::max);
    let label = measure(label.as_deref().unwrap_or(&p.spec.label), sizes::CAPTION);
    let heading = measure(&group.title, sizes::SMALL);
    // Two margins, the title gap, chevron, insets and option gaps.
    heading + 36. + (label + option + 50.).max(146.) <= width
}
