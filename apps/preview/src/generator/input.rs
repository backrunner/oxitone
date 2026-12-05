//! Keyboard-isolated text fields and validation for the Generators window.
use crate::{
    app::preview::Preview, generator::state::GeneratorInputTarget,
    workspace::windows::manager::WindowId,
};
use gpui::{Context, KeyDownEvent};
use serde_json::Value;

impl Preview {
    pub fn start_generator_field(&mut self, target: GeneratorInputTarget, initial: String) {
        if self
            .document
            .generators
            .active_input
            .as_ref()
            .is_some_and(|(current, _)| current == &target)
        {
            return;
        }
        if !self.commit_generator_field() {
            return;
        }
        let ui = &mut self.document.generators;
        ui.active_input = Some((target, initial));
        ui.select_all = true;
        ui.error = None;
    }

    pub fn commit_generator_field(&mut self) -> bool {
        let Some((target, text)) = self.document.generators.active_input.take() else {
            return true;
        };
        let ui = &mut self.document.generators;
        match target {
            GeneratorInputTarget::StartBeat => ui.start_beat = text,
            GeneratorInputTarget::DurationBeats => ui.duration_beats = text,
            GeneratorInputTarget::McpId => ui.mcp_id = text,
            GeneratorInputTarget::McpName => ui.mcp_name = text,
            GeneratorInputTarget::McpUrl => ui.mcp_url = text,
            GeneratorInputTarget::McpTokenEnv => ui.mcp_token_env = text,
            GeneratorInputTarget::McpCommand => ui.mcp_command = text,
            GeneratorInputTarget::McpArgs => ui.mcp_args = text,
            GeneratorInputTarget::Field(field_id) => {
                return self.commit_action_field(field_id, text)
            }
        }
        self.document.generators.error = None;
        true
    }

    fn commit_action_field(&mut self, field_id: String, text: String) -> bool {
        let Some((gen_handle, action)) = self.active_generator().and_then(|g| {
            self.active_generator_action(g)
                .map(|a| (g.handle.clone(), a.clone()))
        }) else {
            return true;
        };
        let key = format!("{gen_handle}/{}", action.id);
        let kind = action
            .fields
            .iter()
            .find(|f| f.id == field_id)
            .map_or("text", |f| f.kind.as_str());
        let value = if kind == "number" {
            if text.trim().is_empty() {
                None
            } else if let Ok(num) = text.trim().parse::<f64>() {
                if num.is_finite() {
                    Some(Value::from(num))
                } else {
                    self.document.generators.error = Some("Enter a finite number".into());
                    self.document.generators.active_input =
                        Some((GeneratorInputTarget::Field(field_id), text));
                    return false;
                }
            } else {
                self.document.generators.error = Some("Enter a valid number".into());
                self.document.generators.active_input =
                    Some((GeneratorInputTarget::Field(field_id), text));
                return false;
            }
        } else {
            Some(Value::String(text))
        };
        let map = self
            .document
            .generators
            .field_values
            .entry(key)
            .or_default();
        if let Some(v) = value {
            map.insert(field_id, v);
        } else {
            map.remove(&field_id);
        }
        self.document.generators.error = None;
        true
    }

    fn is_multiline_target(&self, target: &GeneratorInputTarget) -> bool {
        let GeneratorInputTarget::Field(field_id) = target else {
            return false;
        };
        self.active_generator()
            .and_then(|g| self.active_generator_action(g))
            .is_some_and(|a| {
                a.fields
                    .iter()
                    .any(|f| f.id == *field_id && f.kind == "textarea")
            })
    }

    pub fn generator_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        if !self.document.generators.open
            || self.document.windows.front() != Some(WindowId::Generators)
        {
            return false;
        }
        let Some(target) = self
            .document
            .generators
            .active_input
            .as_ref()
            .map(|(t, _)| t.clone())
        else {
            return false;
        };
        let multiline = self.is_multiline_target(&target);
        let ui = &mut self.document.generators;
        let Some((_, text)) = ui.active_input.as_mut() else {
            return false;
        };
        let key = &event.keystroke;
        let command = key.modifiers.platform || key.modifiers.control;
        match key.key.as_str() {
            "escape" => {
                ui.active_input = None;
                ui.error = None;
            }
            "enter" => {
                if multiline && key.modifiers.shift {
                    if ui.select_all {
                        text.clear();
                    }
                    if text.chars().count() < 4096 {
                        text.push('\n');
                    }
                    ui.select_all = false;
                } else {
                    self.commit_generator_field();
                }
            }
            "a" if command => ui.select_all = true,
            "backspace" => {
                if ui.select_all {
                    text.clear();
                } else {
                    text.pop();
                }
                ui.select_all = false;
            }
            "v" if command => {
                if let Some(clip) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    if ui.select_all {
                        text.clear();
                    }
                    let clean = if multiline {
                        clip.replace("\r\n", "\n")
                            .replace('\r', "\n")
                            .chars()
                            .filter(|c| !c.is_control() || *c == '\n')
                            .collect::<String>()
                    } else {
                        clip.replace(['\r', '\n'], " ")
                            .chars()
                            .filter(|c| !c.is_control())
                            .collect::<String>()
                    };
                    text.extend(clean.chars().take(4096));
                    *text = text.chars().take(4096).collect();
                    ui.select_all = false;
                }
            }
            _ if command || key.modifiers.alt => {}
            _ => {
                if let Some(ch) = &key.key_char {
                    if ui.select_all {
                        text.clear();
                    }
                    text.extend(ch.chars().take(4096));
                    *text = text.chars().take(4096).collect();
                    ui.select_all = false;
                }
            }
        }
        cx.stop_propagation();
        cx.notify();
        true
    }
}
