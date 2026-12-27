//! Compact windows keep the controls in reach by paging only the source diagrams.
use crate::{
    plugin::panel::window::PluginWindow,
    ui::{icons::Icon, tokens::font},
};
use gpui::{prelude::*, *};

#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub columns: usize,
    pub narrow: bool,
    pub companion: bool,
    page: usize,
    count: usize,
}

impl Layout {
    pub fn new(width: f32, plots: usize, tape: bool, selected: usize) -> Self {
        let count = plots + usize::from(tape);
        let columns = if tape && width >= crate::plugin::panel::fit::WIDE {
            3
        } else if plots > 1 && width >= 720. {
            2
        } else {
            1
        };
        Self {
            columns,
            narrow: width < 720.,
            companion: false,
            page: selected.min(count.saturating_sub(1)),
            count,
        }
    }

    /// Add a column for a hardware display when every diagram keeps a useful width.
    pub fn with_companion(mut self, width: f32, wanted: bool) -> Self {
        if wanted && !self.narrow && (self.count == 1 || width >= crate::plugin::panel::fit::WIDE) {
            self.columns = self.count + 1;
            self.companion = true;
        }
        self
    }

    pub fn visible(self, index: usize) -> bool {
        index < self.count && (!self.narrow || self.page == index)
    }

    fn adjacent(self, next: bool) -> usize {
        if self.count <= 1 {
            return 0;
        }
        (self.page + if next { 1 } else { self.count - 1 }) % self.count
    }

    pub fn heading(
        self,
        title: String,
        detail: Div,
        this: &PluginWindow,
        cx: &mut Context<PluginWindow>,
    ) -> Div {
        let t = this.screen_theme();
        let paged = self.narrow && self.count > 1;
        let heading = div()
            .px_3()
            .h(px(36.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .text_size(px(font::BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(div().flex_1().min_w_0().child(detail));
        if !paged {
            return heading;
        }
        heading.child(
            div()
                .flex()
                .items_center()
                .flex_shrink_0()
                .child(self.button(false, this, cx))
                .child(
                    div()
                        .text_size(px(font::CAPTION))
                        .text_color(rgb(t.text))
                        .child(format!("{} / {}", self.page + 1, self.count)),
                )
                .child(self.button(true, this, cx)),
        )
    }

    fn button(
        self,
        next: bool,
        this: &PluginWindow,
        cx: &mut Context<PluginWindow>,
    ) -> Stateful<Div> {
        let (key, icon, label) = if next {
            ("plot-next", Icon::Right, "Next source view")
        } else {
            ("plot-prev", Icon::Left, "Previous source view")
        };
        let bounds = this.parameter_bounds.clone();
        this.screen_theme()
            .icon_button(key, icon, label)
            .relative()
            .child(
                canvas(
                    move |area, _, _| {
                        bounds.borrow_mut().insert(key.into(), area);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.focus(window, cx);
                this.compact_plot = self.adjacent(next);
                this.graph_selected = None;
                this.choice_open = None;
                cx.notify();
            }))
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/plot/navigation.rs"]
mod tests;
