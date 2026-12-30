//! A real text input keeps IME, selection, clipboard and undo local to the modal.
use super::state::ExportUi;
use crate::{
    app::preview::Preview,
    ui::{controls::tip, tokens::font},
};
use gpui::{prelude::*, *};
use gpui_component::{
    input::{Input, InputEvent, InputState},
    Sizable,
};
use oxitone_render::StemMode;
use std::{ops::Range, path::Path};

pub(super) struct PathEditor {
    original: String,
    input: Entity<InputState>,
    _subscription: Subscription,
}

/// Select the editable part of the filename, leaving its folder and codec intact.
fn selection(value: &str, stems: bool) -> Range<usize> {
    let file = Path::new(value);
    let Some(name) = file
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| value.ends_with(s))
    else {
        return value.len()..value.len();
    };
    let stem = if stems {
        name.strip_suffix("-stems").unwrap_or(name)
    } else {
        file.file_stem().and_then(|s| s.to_str()).unwrap_or(name)
    };
    let start = value.len() - name.len();
    start..start + stem.len()
}

impl ExportUi {
    pub(crate) fn finish_path_edit(&mut self) {
        self.editor = None;
    }

    pub(super) fn commit_path_edit(&mut self, cx: &App) {
        if let Some(editor) = self.editor.take() {
            self.update_path(editor.input.read(cx).value().to_string());
        }
    }

    fn update_path(&mut self, path: String) {
        if self.output_path != path {
            self.output_path = path;
            self.replace_target = None;
            self.report = None;
            self.error = None;
        }
    }

    pub(crate) fn editing_path(&self, window: &Window, cx: &App) -> bool {
        self.editor.as_ref().is_some_and(|e| {
            e.input
                .read(cx)
                .focus_handle(cx)
                .contains_focused(window, cx)
        })
    }
}

impl Preview {
    pub(crate) fn edit_export_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = &mut self.document.export;
        if !state.open || state.running {
            return;
        }
        let original = state.output_path.clone();
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx).placeholder("Output path");
            input.set_value(original.clone(), window, cx);
            input.set_selected_range(selection(&original, state.stems != StemMode::None), cx);
            input
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, input, event: &InputEvent, window, cx| {
                let state = &mut this.document.export;
                if state.editor.as_ref().is_none_or(|e| &e.input != input) {
                    return;
                }
                match event {
                    InputEvent::Change => state.update_path(input.read(cx).value().to_string()),
                    InputEvent::PressEnter { .. } => {
                        state.commit_path_edit(cx);
                        this.workspace_focus.focus(window, cx);
                    }
                    InputEvent::Blur => state.commit_path_edit(cx),
                    _ => return,
                }
                cx.notify();
            },
        );
        input.read(cx).focus_handle(cx).focus(window, cx);
        state.editor = Some(PathEditor {
            input,
            original,
            _subscription: subscription,
        });
        cx.notify();
    }

    pub(crate) fn export_path_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let state = &mut self.document.export;
        if !state.editing_path(window, cx) {
            return false;
        }
        if event.keystroke.key == "escape" {
            let Some(editor) = &state.editor else {
                return false;
            };
            if editor.input.update(cx, |input, cx| {
                input.marked_text_range(window, cx).is_some()
            }) {
                return true;
            }
            state.output_path.clone_from(&editor.original);
            state.finish_path_edit();
            self.workspace_focus.focus(window, cx);
            cx.stop_propagation();
            cx.notify();
        }
        true
    }
}

pub(super) fn field(this: &Preview, cx: &Context<Preview>) -> AnyElement {
    let exp = &this.document.export;
    let t = this.theme;
    if let Some(editor) = &exp.editor {
        return div()
            .flex_1()
            .min_w_0()
            .child(
                Input::new(&editor.input)
                    .id("export-path-editor")
                    .small()
                    .aria_label("Audio output path")
                    .h(px(30.)),
            )
            .into_any_element();
    }
    let hint = exp.output_path.clone();
    t.display()
        .id("export-path-field")
        .flex_1()
        .min_w_0()
        .h(px(30.))
        .px_2()
        .when(!exp.running, |d| d.cursor(CursorStyle::IBeam))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis_start()
                .text_size(px(font::SMALL))
                .child(exp.output_path.clone()),
        )
        .tooltip(move |_, cx| tip(t, hint.clone(), cx))
        .on_click(cx.listener(|this, _, w, cx| this.edit_export_path(w, cx)))
        .into_any_element()
}

#[cfg(test)]
#[path = "../../tests/unit/export/path_editor.rs"]
mod tests;
