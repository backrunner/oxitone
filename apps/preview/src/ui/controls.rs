//! Shared native controls; semantic palette stays in theme.rs, metrics in ui_tokens.rs.
use crate::{
    app::preview::alpha,
    ui::theme::Theme,
    ui::tokens::{elevation, font, radius, size, Elevation},
};
use gpui::{prelude::*, *};
impl Theme {
    fn control(self, id: impl Into<SharedString>, label: impl Into<SharedString>) -> Stateful<Div> {
        div()
            .id(ElementId::Name(id.into()))
            .px(px(10.))
            .h(px(size::CONTROL))
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .rounded(px(radius::MD))
            .bg(rgb(self.button))
            .text_color(rgb(self.text))
            .text_size(px(font::SMALL))
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .child(label.into())
    }

    pub fn button(
        self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
    ) -> Stateful<Div> {
        self.control(id, label)
            .hover(move |style| style.bg(rgb(self.button_hover)))
            .active(move |style| style.bg(rgb(self.selected)))
    }

    pub fn ghost(
        self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
    ) -> Stateful<Div> {
        self.button(id, label).bg(alpha(self.bg, 0.))
    }

    pub fn primary(
        self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
    ) -> Stateful<Div> {
        self.control(id, label)
            .bg(rgb(self.accent))
            .text_color(rgb(self.on_accent))
            .font_weight(FontWeight::SEMIBOLD)
            .hover(move |s| s.bg(alpha(self.accent, 0.85)))
            .active(move |s| s.bg(alpha(self.accent, 0.7)))
    }

    pub fn icon_button(
        self,
        id: impl Into<SharedString>,
        kind: crate::ui::icons::Icon,
        tip: &'static str,
    ) -> Stateful<Div> {
        self.ghost(id, "")
            .px_0()
            .w(px(size::ICON_BUTTON))
            .child(crate::ui::icons::icon(kind, self.muted))
            .tooltip(move |_, cx| tip_view(self, tip, cx))
    }

    pub fn icon_tool(
        self,
        id: impl Into<SharedString>,
        kind: crate::ui::icons::Icon,
        tip: &'static str,
        selected: bool,
    ) -> Stateful<Div> {
        self.tool(id, "", selected)
            .px_0()
            .w(px(size::ICON_BUTTON))
            .child(crate::ui::icons::icon(
                kind,
                if selected { self.accent } else { self.muted },
            ))
            .tooltip(move |_, cx| tip_view(self, tip, cx))
    }

    /// Recessed well grouping related tools, like a segmented control.
    pub fn tool_group(self) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(2.))
            .p(px(2.))
            .rounded(px(radius::LG))
            .bg(rgb(self.inset))
            .border_1()
            .border_color(alpha(self.border, 0.8))
            .flex_shrink_0()
    }

    /// Recessed display used by counters, tempo and meters.
    pub fn display(self) -> Div {
        div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .rounded(px(radius::LG))
            .bg(rgb(self.inset))
            .border_1()
            .border_color(alpha(self.border_strong, 0.7))
    }

    /// Hairline separating toolbar groups.
    pub fn separator(self) -> Div {
        div()
            .w(px(1.))
            .h(px(18.))
            .flex_shrink_0()
            .bg(rgb(self.border))
    }

    pub fn surface(self) -> Div {
        div()
            .bg(rgb(self.panel))
            .rounded(px(radius::XL))
            .border_1()
            .border_color(rgb(self.border_strong))
            .shadow(elevation(self, Elevation::Floating))
    }

    pub fn tool(
        self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        selected: bool,
    ) -> Stateful<Div> {
        self.ghost(id, label).when(selected, |d| {
            d.bg(rgb(self.selected)).text_color(rgb(self.accent))
        })
    }

    /// Compact latching toggle (mute, solo) filled with its semantic color when active.
    pub fn toggle_chip(
        self,
        id: impl Into<SharedString>,
        label: &'static str,
        active: bool,
        color: u32,
    ) -> Stateful<Div> {
        div()
            .id(ElementId::Name(id.into()))
            .w(px(22.))
            .h(px(size::CHIP))
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .rounded(px(radius::SM))
            .text_size(px(font::CAPTION))
            .font_weight(FontWeight::BOLD)
            .cursor_pointer()
            .map(|d| {
                if active {
                    d.bg(rgb(color)).text_color(rgb(self.on_color(color)))
                } else {
                    d.bg(rgb(self.button))
                        .text_color(rgb(self.muted))
                        .hover(move |s| s.bg(rgb(self.button_hover)).text_color(rgb(self.text)))
                }
            })
            .child(label)
    }

    pub fn label(self, text: impl Into<SharedString>) -> Div {
        div()
            .text_size(px(font::BODY))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(self.muted))
            .child(text.into())
    }

    pub fn tab(self, id: &'static str, label: String, selected: bool) -> Stateful<Div> {
        div()
            .id(id)
            .h_full()
            .flex()
            .items_center()
            .px_1()
            .border_b_2()
            .border_color(if selected {
                rgb(self.accent)
            } else {
                alpha(self.border, 0.)
            })
            .text_size(px(font::SMALL))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(if selected { self.text } else { self.muted }))
            .cursor_pointer()
            .hover(move |s| s.text_color(rgb(self.text)))
            .child(label)
    }
}

fn tip_view(theme: Theme, text: &'static str, cx: &mut App) -> AnyView {
    tip(theme, text, cx)
}

/// Themed tooltip view for any element.
pub fn tip(theme: Theme, text: impl Into<SharedString>, cx: &mut App) -> AnyView {
    cx.new(|_| ButtonTip {
        text: text.into(),
        theme,
    })
    .into()
}

struct ButtonTip {
    text: SharedString,
    theme: Theme,
}
impl Render for ButtonTip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.theme
            .surface()
            .rounded(px(radius::MD))
            .px_2()
            .py_1()
            .font_family(crate::ui::theme::UI_FONT)
            .text_size(px(font::SMALL))
            .text_color(rgb(self.theme.text))
            .child(self.text.clone())
    }
}
