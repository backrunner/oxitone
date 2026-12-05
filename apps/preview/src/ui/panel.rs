//! Panel chrome shared by docked editors: title bars, overline labels and empty states.
use crate::{
    ui::icons::{icon, Icon},
    ui::theme::Theme,
    ui::tokens::{elevation, font, radius, size, space, Elevation},
};
use gpui::{prelude::*, *};

impl Theme {
    /// Title bar for a docked panel. Icons stay neutral so color is reserved for state;
    /// callers append context, tools and actions as children.
    pub fn panel_header(self, kind: Icon, title: &'static str) -> Div {
        self.panel_bar().child(self.panel_title(kind, title))
    }

    /// Empty panel title bar for callers that size or align the title themselves.
    pub fn panel_bar(self) -> Div {
        div()
            .h(px(size::PANEL_HEADER))
            .flex_shrink_0()
            .px_3()
            .flex()
            .items_center()
            .gap_2()
            .bg(rgb(self.panel))
            .border_b_1()
            .border_color(rgb(self.border))
    }

    /// Icon and title group; an empty title leaves only the icon (floating editors).
    pub fn panel_title(self, kind: Icon, title: &'static str) -> Div {
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_2()
            .child(icon(kind, self.muted))
            .when(!title.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(font::BODY))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(self.text))
                        .child(title),
                )
            })
    }

    /// Secondary context after a panel title, such as the edited Pattern or channel.
    /// `tint` adds the owning Track's color swatch.
    pub fn panel_context(self, tint: Option<u32>, text: impl Into<SharedString>) -> Div {
        div()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(space::SM))
            .child(div().h(px(14.)).w(px(1.)).bg(rgb(self.border_strong)))
            .when_some(tint, |d, tint| {
                d.child(
                    div()
                        .size(px(8.))
                        .flex_shrink_0()
                        .rounded(px(radius::XS))
                        .bg(rgb(tint)),
                )
            })
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(font::SMALL))
                    .text_color(rgb(self.muted))
                    .child(text.into()),
            )
    }

    /// Small uppercase section label used above lists and beside lanes.
    pub fn overline(self, text: &'static str) -> Div {
        div()
            .text_size(px(font::MICRO))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(self.faint))
            .child(text.to_uppercase())
    }

    /// Modal dialog shell; callers set width, padding and content.
    pub fn dialog(self) -> Div {
        div()
            .rounded(px(radius::XL))
            .bg(rgb(self.panel))
            .border_1()
            .border_color(rgb(self.border_strong))
            .shadow(elevation(self, Elevation::Modal))
    }

    /// Title line of a dialog.
    pub fn dialog_title(self, text: &'static str) -> Div {
        div()
            .text_size(px(font::DISPLAY))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(self.text))
            .child(text)
    }

    /// Centered placeholder for an editor with nothing to show yet.
    pub fn empty_state(self, title: &'static str, hint: &'static str) -> Div {
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(space::XS))
            .child(
                div()
                    .text_size(px(font::SMALL))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(self.muted))
                    .child(title),
            )
            .child(
                div()
                    .text_size(px(font::CAPTION))
                    .text_color(rgb(self.faint))
                    .child(hint),
            )
    }
}
