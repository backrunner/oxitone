//! Filter the accepted snapshot only. Text input and IME stay inside GPUI.
use super::{rows::Rows, DetailTab, PluginWindow};
use crate::ui::icons::Icon;
use gpui::{prelude::*, *};
use gpui_component::{
    input::{Input, InputEvent, InputState},
    Sizable,
};

pub(crate) struct Search {
    pub(crate) input: Entity<InputState>,
    terms: Vec<String>,
    pub(super) results: Option<Rows>,
    _subscription: Subscription,
}

impl PluginWindow {
    /// Only the query or a replacement descriptor changes the text matches.
    /// Selecting a different tab closes the field and drops its index.
    pub(crate) fn refresh_parameter_search(&mut self) {
        if self.find.is_none() {
            return;
        }
        let rows = self.parameter_rows();
        if let Some(search) = self.find.as_mut() {
            search.results = self
                .details
                .as_ref()
                .filter(|_| !search.terms.is_empty())
                .map(|details| {
                    rows.keeping(|i| {
                        let spec = &details.parameters[i].spec;
                        matches(&search.terms, &spec.label, &spec.id)
                    })
                });
        }
    }

    pub(crate) fn find_focused(&self, w: &Window, cx: &App) -> bool {
        self.find
            .as_ref()
            .is_some_and(|s| s.input.read(cx).focus_handle(cx).contains_focused(w, cx))
    }

    pub(crate) fn change_tab(&mut self, tab: DetailTab, w: &mut Window, cx: &mut Context<Self>) {
        self.tab = tab;
        self.find = None;
        self.choice_open = None;
        self.scroll.set_offset(Point::default());
        self.focus(w, cx);
        cx.notify();
    }

    pub(crate) fn find_parameters(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.parameter_list() {
            self.change_tab(DetailTab::Parameters, w, cx);
        }
        if let Some(search) = &self.find {
            search.input.update(cx, |s, cx| {
                s.focus_handle(cx).focus(w, cx);
                s.select_all(w, cx);
            });
            return;
        }
        let input = cx.new(|cx| InputState::new(w, cx).placeholder("Find parameter by name or ID"));
        let subscription =
            cx.subscribe_in(&input, w, |this, input, event: &InputEvent, window, cx| {
                let Some(search) = this.find.as_mut().filter(|s| &s.input == input) else {
                    return;
                };
                match event {
                    InputEvent::Change => {
                        search.terms = words(&input.read(cx).value());
                        this.refresh_parameter_search();
                        this.scroll.set_offset(Point::default());
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } => this.focus(window, cx),
                    _ => {}
                }
            });
        input.read(cx).focus_handle(cx).focus(w, cx);
        self.find = Some(Search {
            input,
            terms: Vec::new(),
            results: None,
            _subscription: subscription,
        });
        cx.notify();
    }

    pub(crate) fn dismiss_find(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.find = None;
        self.scroll.set_offset(Point::default());
        self.focus(w, cx);
        cx.notify();
    }
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_lowercase).collect()
}

fn matches(terms: &[String], label: &str, id: &str) -> bool {
    if terms.is_empty() {
        return true;
    }
    let label = label.to_lowercase();
    let id = id.to_lowercase();
    terms.iter().all(|t| label.contains(t) || id.contains(t))
}

pub(super) fn bar(this: &PluginWindow, cx: &Context<PluginWindow>) -> Option<Div> {
    let search = this.find.as_ref()?;
    Some(
        div()
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .pb_1()
            .flex_shrink_0()
            .capture_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                let key = &e.keystroke;
                if key.key != "escape" || key.modifiers.modified() {
                    return;
                }
                if this.find.as_ref().is_some_and(|s| {
                    s.input
                        .update(cx, |i, cx| i.marked_text_range(w, cx).is_some())
                }) {
                    return;
                }
                this.dismiss_find(w, cx);
                cx.stop_propagation();
            }))
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&search.input)
                        .id("plugin-find-field")
                        .small()
                        .h(px(26.))
                        .aria_label("Find parameter by name or ID")
                        .cleanable(true),
                ),
            )
            .child(
                this.theme
                    .icon_button("plugin-find-close", Icon::Close, "Close search · Esc")
                    .on_click(cx.listener(|this, _, w, cx| this.dismiss_find(w, cx))),
            ),
    )
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/parameters/search.rs"]
mod tests;
