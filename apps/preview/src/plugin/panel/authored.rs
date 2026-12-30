//! Layout for an author-supplied control list or a plain external descriptor.
//! Keep the declared order, including selectors interleaved with continuous controls.
use super::{
    rows::{append, flush_row},
    selector,
    window::{DetailTab, PluginWindow},
};
use crate::{
    plugin::{
        appearance::Device,
        controls::input,
        layout::model::{Control, Group, Page},
    },
    ui::tokens::font,
};
use gpui::{prelude::*, *};

const SPLIT: f32 = 720.;
const SIDE: f32 = 64.;

fn has_plot(page: &Page) -> bool {
    page.groups
        .iter()
        .any(|g| g.controls.iter().any(Control::visual))
}

/// Keep two long modules reachable without moving their graphs offscreen.
pub(super) fn pin(page: &Page, width: f32, height: f32) -> bool {
    width < SPLIT
        && height < 740.
        && page.groups.len() == 2
        && has_plot(page)
        && page
            .groups
            .iter()
            .all(|g| g.title.chars().count() as f32 * 12. + 18. <= width * 0.5)
}

impl PluginWindow {
    pub(crate) fn lone_fader(&self) -> bool {
        self.device == Device::External
            && self.height >= 250.
            && self.panel.as_ref().is_some_and(|layout| {
                let [page] = layout.pages.as_slice() else {
                    return false;
                };
                let [group] = page.groups.as_slice() else {
                    return false;
                };
                matches!(group.controls.as_slice(), [Control::Fader { .. }])
            })
    }

    pub(super) fn authored_title(&self) -> Option<&str> {
        let layout = self.panel.as_ref()?;
        (self.device == Device::External
            && self.tab == DetailTab::Panel
            && (self.width >= 540. || layout.pages.len() == 1))
            .then_some(layout.title.as_str())
    }
}

pub(super) fn wordmark(title: &str, this: &PluginWindow) -> Stateful<Div> {
    let theme = this.panel_theme();
    let title = title.to_owned();
    let space = if !this.inline_host() && this.panel.as_ref().is_some_and(|p| p.pages.len() == 1) {
        this.width - 112.
    } else {
        this.width * 0.37
    };
    div()
        .id("plugin-wordmark")
        .pl_1()
        .mr_3()
        .min_w_0()
        .max_w(px(space.clamp(72., 300.)))
        .font_family("Avenir Next")
        .font_weight(FontWeight::BOLD)
        .text_size(px(17.))
        .line_height(px(23.))
        .text_color(rgb(theme.text))
        .truncate()
        .child(title.clone())
        .tooltip(move |_, cx| crate::ui::controls::tip(theme, title.clone(), cx))
}

fn in_pairs(page: &Page, width: f32) -> bool {
    width >= SPLIT && (page.groups.len() > 2 || has_plot(page) || width >= 920.)
}

fn fits_half(group: &Group, width: f32) -> bool {
    group.columns as f32 * 82. + 20. <= width * 0.5
}

fn side_title(group: &Group, width: f32, cx: &App) -> bool {
    width < SPLIT
        && selector::measure(&group.title, font::SMALL, cx) + 12. <= SIDE
        && group.controls.len() <= group.columns as usize
        && group.controls.len() as f32 * 76. + SIDE + 18. <= width
        && group
            .controls
            .iter()
            .all(|c| matches!(c, Control::Knob { .. } | Control::Toggle { .. }))
}

pub(super) fn view(
    this: &PluginWindow,
    page: &Page,
    width: f32,
    cx: &mut Context<PluginWindow>,
) -> Div {
    let t = this.panel_theme();
    let focus = this.visible_section();
    let pairs = in_pairs(page, width);
    let mut right = false;
    let mut body = div().w_full().flex().flex_wrap().bg(rgb(t.panel));
    for (index, group) in page.groups.iter().enumerate() {
        if focus.is_some_and(|i| i != index) {
            continue;
        }
        let pair = right
            || (pairs
                && fits_half(group, width)
                && page
                    .groups
                    .get(index + 1)
                    .is_some_and(|g| fits_half(g, width)));
        let span = if pair { 0.5 } else { 1. };
        let area = width * span;
        let side = focus.is_none()
            && page.groups.len() > 2
            && side_title(group, area, cx)
            && width < SPLIT;
        let tight = width < SPLIT && page.groups.len() > 2;
        let inset = if side { SIDE } else { 0. };
        let title = div()
            .pl(px(10.))
            .when(side, |d| d.w(px(SIDE)))
            .when(!side, |d| d.h(px(if tight { 22. } else { 32. })))
            .flex_shrink_0()
            .flex()
            .items_center()
            .text_size(px(if tight { font::SMALL } else { font::BODY }))
            .font_weight(FontWeight::SEMIBOLD)
            .child(div().truncate().child(group.title.clone()));
        let mut module = div()
            .flex_none()
            .w(relative(span))
            .min_w_0()
            .border_color(rgb(t.border))
            .when(index > 0 && !right && focus.is_none(), |d| d.border_t_1())
            .when(right, |d| {
                d.border_l_1().when(index > 1, |d| d.border_t_1())
            })
            .when(side, |d| d.flex().items_center())
            .when(focus.is_none(), |d| d.child(title))
            .when(side || focus.is_some(), |d| d.pt(px(6.)));
        let cells = controls(this, group, area - inset, tight && !pair, cx);
        module = module.child(
            div()
                .when(side, |d| d.flex_1().min_w_0())
                .px_2()
                .pb(px(if tight { 4. } else { 9. }))
                .flex()
                .flex_col()
                .gap_1()
                .children(cells),
        );
        body = body.child(module);
        right = pair && !right;
    }
    body
}

fn controls(
    this: &PluginWindow,
    group: &Group,
    width: f32,
    compact: bool,
    cx: &mut Context<PluginWindow>,
) -> Vec<Div> {
    let details = this.details.as_ref().unwrap();
    let cell = if compact { 75. } else { 82. };
    let cols = group
        .columns
        .min(((width - 18.) / cell).floor().max(1.) as u32);
    let mut rows = Vec::new();
    let mut cells = Vec::new();
    let mut controls = group.controls.iter().peekable();
    while let Some(control) = controls.next() {
        if compact && cols >= 2 && matches!(control, Control::Choice { .. }) {
            if let Some(next @ Control::Choice { .. }) = controls.peek().copied() {
                let half = (width - 26.) / 2.;
                if [control, next]
                    .iter()
                    .all(|c| selector::required(c, details, cx) <= half)
                {
                    flush_row(&mut rows, &mut cells);
                    for c in [control, next] {
                        if let Some(p) = super::rows::binding(details, c) {
                            cells.push(input::view(c, p, this, cx));
                        }
                    }
                    controls.next();
                    flush_row(&mut rows, &mut cells);
                    continue;
                }
            }
        }
        append(control, this, cols, &mut rows, &mut cells, cx);
    }
    flush_row(&mut rows, &mut cells);
    rows
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/panel/authored.rs"]
mod tests;
