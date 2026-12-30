//! A single native editor owns IME, cursor, selection and undo for the active
//! field. Only commit writes to the local form. No document operation is sent.
use super::state::GeneratorInputTarget as Target;
use crate::app::preview::Preview;
use gpui::{prelude::*, *};
use gpui_component::input::{AnyInputState, InputEvent, InputState, TextareaState};
use serde_json::Value;

pub struct FieldEditor {
    pub(super) target: Target,
    pub(super) input: AnyInputState,
    text: String,
    action: Option<String>,
    _subscription: Subscription,
}

fn clean(text: &str, multi: bool) -> String {
    text.replace("\r\n", "\n")
        .chars()
        .map(|ch| match ch {
            '\r' | '\n' if !multi => ' ',
            '\r' => '\n',
            _ => ch,
        })
        .filter(|c| !c.is_control() || (multi && matches!(*c, '\n' | '\t')))
        .take(4096)
        .collect()
}

fn value(text: &str, number: bool) -> Result<Option<Value>, &'static str> {
    if !number {
        return Ok(Some(Value::String(text.to_owned())));
    }
    if text.trim().is_empty() {
        return Ok(None);
    }
    let n: f64 = text.trim().parse().map_err(|_| "Enter a valid number")?;
    if !n.is_finite() {
        return Err("Enter a finite number");
    }
    Ok(Some(Value::from(n)))
}

impl Preview {
    pub fn generator_focused(&self, w: &Window, cx: &App) -> bool {
        self.document.generators.open
            && self
                .document
                .generators
                .active_input
                .as_ref()
                .is_some_and(|e| e.input.focus_handle(cx).contains_focused(w, cx))
    }

    pub(super) fn edit_generator_field(
        &mut self,
        target: Target,
        initial: String,
        multi: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(active) = self.document.generators.active_input.as_ref() {
            if active.target == target {
                active.input.focus_handle(cx).focus(w, cx);
                return;
            }
        }
        if !self.commit_generator_field() {
            self.document
                .generators
                .active_input
                .as_ref()
                .unwrap()
                .input
                .focus_handle(cx)
                .focus(w, cx);
            cx.notify();
            return;
        }
        let input = if multi {
            AnyInputState::Textarea(cx.new(|cx| {
                let mut i = TextareaState::new(w, cx)
                    .rows(3)
                    .soft_wrap(true)
                    .submit_on_enter(true);
                i.set_value(initial.clone(), w, cx);
                i.set_selected_range(initial.len()..initial.len(), cx);
                i
            }))
        } else {
            AnyInputState::Input(cx.new(|cx| {
                let mut i = InputState::new(w, cx);
                i.set_value(initial.clone(), w, cx);
                i.set_selected_range(0..initial.len(), cx);
                i
            }))
        };
        let subscription = match &input {
            AnyInputState::Input(e) => cx.subscribe_in(e, w, |this, e, event, w, cx| {
                this.generator_event(AnyInputState::Input(e.clone()), event, w, cx)
            }),
            AnyInputState::Textarea(e) => cx.subscribe_in(e, w, |this, e, event, w, cx| {
                this.generator_event(AnyInputState::Textarea(e.clone()), event, w, cx)
            }),
            _ => unreachable!(),
        };
        input.focus_handle(cx).focus(w, cx);
        let action = self.generator_action_key();
        let ui = &mut self.document.generators;
        ui.picker = None;
        ui.active_input = Some(FieldEditor {
            target,
            input,
            text: initial,
            action,
            _subscription: subscription,
        });
        ui.error = None;
        cx.notify();
    }

    fn generator_event(
        &mut self,
        input: AnyInputState,
        event: &InputEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ui = &mut self.document.generators;
        let Some(editor) = ui.active_input.as_mut().filter(|e| e.input == input) else {
            return;
        };
        match event {
            InputEvent::Change => {
                let raw = input.value(cx);
                let text = clean(&raw, matches!(input, AnyInputState::Textarea(_)));
                if text != raw.as_ref() {
                    match &input {
                        AnyInputState::Input(e) => {
                            e.update(cx, |i, cx| i.set_value(text.clone(), w, cx))
                        }
                        AnyInputState::Textarea(e) => {
                            e.update(cx, |i, cx| i.set_value(text.clone(), w, cx))
                        }
                        _ => unreachable!(),
                    }
                }
                editor.text = text;
                if ui.error.take().is_none() {
                    return;
                }
            }
            InputEvent::PressEnter {
                shift: true,
                secondary: false,
            } if matches!(input, AnyInputState::Textarea(_)) => return,
            InputEvent::PressEnter { .. } | InputEvent::Blur => {
                if self.commit_generator_field() && matches!(event, InputEvent::PressEnter { .. }) {
                    self.workspace_focus.focus(w, cx);
                }
            }
            _ => return,
        }
        cx.notify();
    }

    pub(super) fn cancel_generator_field(
        &mut self,
        e: &KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if e.keystroke.key != "escape" || !self.generator_focused(w, cx) {
            return;
        }
        let ui = &mut self.document.generators;
        let marked = match ui.active_input.as_ref().map(|e| &e.input) {
            Some(AnyInputState::Input(e)) => {
                e.update(cx, |i, cx| i.marked_text_range(w, cx).is_some())
            }
            Some(AnyInputState::Textarea(e)) => {
                e.update(cx, |i, cx| i.marked_text_range(w, cx).is_some())
            }
            _ => false,
        };
        if !marked {
            ui.active_input = None;
            ui.error = None;
            self.workspace_focus.focus(w, cx);
            cx.stop_propagation();
            cx.notify();
        }
    }

    fn generator_action_key(&self) -> Option<String> {
        let entry = self.active_generator()?;
        let action = self.active_generator_action(entry)?;
        Some(format!("{}/{}", entry.handle, action.id))
    }

    pub fn commit_generator_field(&mut self) -> bool {
        let Some(editor) = self.document.generators.active_input.take() else {
            return true;
        };
        let ui = &mut self.document.generators;
        match &editor.target {
            Target::StartBeat => ui.start_beat = editor.text,
            Target::DurationBeats => ui.duration_beats = editor.text,
            Target::McpId => ui.mcp_id = editor.text,
            Target::McpName => ui.mcp_name = editor.text,
            Target::McpUrl => ui.mcp_url = editor.text,
            Target::McpTokenEnv => ui.mcp_token_env = editor.text,
            Target::McpCommand => ui.mcp_command = editor.text,
            Target::McpArgs => ui.mcp_args = editor.text,
            Target::Field(id) => {
                let Some(key) = self
                    .generator_action_key()
                    .filter(|k| Some(k) == editor.action.as_ref())
                else {
                    return true;
                };
                let Some(field) = self
                    .active_generator()
                    .and_then(|g| self.active_generator_action(g))
                    .and_then(|a| a.fields.iter().find(|f| &f.id == id))
                else {
                    return true;
                };
                let parsed = value(&editor.text, field.kind == "number");
                let ui = &mut self.document.generators;
                match parsed {
                    Ok(Some(v)) => {
                        ui.field_values
                            .entry(key)
                            .or_default()
                            .insert(id.clone(), v);
                    }
                    Ok(None) => {
                        if let Some(fields) = ui.field_values.get_mut(&key) {
                            fields.remove(id);
                        }
                    }
                    Err(message) => {
                        ui.error = Some(message.to_owned());
                        ui.active_input = Some(editor);
                        return false;
                    }
                }
            }
        }
        self.document.generators.error = None;
        true
    }
}

#[cfg(test)]
#[path = "../../tests/unit/generator/input.rs"]
mod tests;
